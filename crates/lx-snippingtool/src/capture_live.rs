//! Módulo: `capture_live`
//! Objetivos: Seleção retangular experimental, com barra de ferramentas (`live_bar`), sobre o desktop ao vivo no GNOME Wayland (`--timing live`), em superfície Wayland nativa (`xdg-shell`, ARGB8888), aceitando apenas um quadro do `ScreenCast` comprovadamente sem o seletor; `--prototype-live` imprime a medição. A captura padrão continua congelada.
//! Principais itens: `capture`, `run`, `App`, `Handoff`, `LiveOutcome`, `Shared`, `Report`, `contamination`, `unchanged_fraction`, `blackened_fraction`, `locate_marker`, `surface_viewport`, `selection_pixels`, `draw_outline`, `draw_label`
//! Observação: usa janela maximizada porque o GNOME pinta preto atrás de janelas em tela cheia.
//! Última alteração: 2026-12-21

use std::fs::{self, File};
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::fs::FileExt;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use ashpd::desktop::screencast::{CursorMode, SourceType};
use lx_snip_core::capture::Selection;
use lx_snip_core::export::{encode_rgba, ExportFormat};
use lx_snip_core::geometry::{PixelSize, ViewportTransform};
use lx_snip_core::platform::CapturedImage;
use lx_snip_core::scene::{Point, Rect};
use pipewire as pw;
use pw::spa;
use spa::pod::Pod;
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{
    wl_buffer, wl_compositor, wl_keyboard, wl_pointer, wl_registry, wl_seat, wl_shm, wl_shm_pool,
    wl_surface,
};
use wayland_client::{delegate_noop, Connection, Dispatch, QueueHandle, WEnum};
use wayland_protocols::wp::presentation_time::client::{wp_presentation, wp_presentation_feedback};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

use crate::capture_wayland::{
    extract_and_convert_spa_frame, open_screencast_session_with_options, screen_format_pod,
    WaylandSourceBinding,
};
use crate::capture_x11::create_anonymous_shm_file;
use crate::live_bar::{BarAction, LiveBar, ToolMode};
use crate::recorder::RecordingTarget;

/// Cor do seletor em BGRA pré-multiplicado, como o `wl_shm` `Argb8888` espera em little-endian.
const MARKER_BGRA: [u8; 4] = [0, 255, 0, 255];
/// A mesma cor nos quadros RGBA do `ScreenCast`.
const MARKER_RGB: [u8; 3] = [0, 255, 0];
/// Espessura da borda marcadora em pixels lógicos.
const BORDER: u32 = 1;
/// Contaminação abaixo da qual um quadro é considerado sem o seletor.
const CLEAN_LIMIT: f32 = 0.02;
/// Tempo de observação depois da confirmação.
const OBSERVE: Duration = Duration::from_millis(2000);

/// Quadro RGBA recebido do `ScreenCast`.
/// Armazena: `rgba`, `width` e `height` | Principais métodos: `pixel`.
#[derive(Debug, Clone)]
struct Frame {
    /// Pixels RGBA8.
    rgba: Vec<u8>,
    /// Largura em pixels.
    width: u32,
    /// Altura em pixels.
    height: u32,
}

impl Frame {
    /// Lê a cor de um ponto, limitada às bordas do quadro.
    /// Input: `point` em pixels da fonte | Output: canais RGB.
    fn pixel(&self, point: Point) -> [u8; 3] {
        let x = (point.x.max(0.0) as u32).min(self.width.saturating_sub(1));
        let y = (point.y.max(0.0) as u32).min(self.height.saturating_sub(1));
        let start = (y as usize * self.width as usize + x as usize) * 4;
        match self.rgba.get(start..start + 3) {
            Some([r, g, b]) => [*r, *g, *b],
            _ => [0; 3],
        }
    }
}

/// Medição de um quadro observado depois da confirmação.
/// Armazena: `millis` e `contamination` | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, Copy)]
struct Sample {
    /// Milissegundos desde a confirmação da seleção.
    millis: u128,
    /// Parcela estimada do seletor misturada na borda da tela (0 a 1).
    contamination: f32,
}

/// Estado trocado entre a thread do `PipeWire` e a do seletor.
/// Armazena: `latest`, `baseline`, `border`, `inner`, `armed`, `removed`, `samples`, `clean`, `presented`, `quit` e `error` | Principais métodos: `observe`.
#[derive(Debug, Default)]
struct Shared {
    /// Último quadro recebido.
    latest: Option<Arc<Frame>>,
    /// Quadro anterior à abertura do seletor.
    baseline: Option<Arc<Frame>>,
    /// Pontos da borda marcadora em pixels da fonte.
    border: Vec<Point>,
    /// Pontos internos do seletor em pixels da fonte.
    inner: Vec<Point>,
    /// Indica que a janela do seletor já foi destruída.
    removed: bool,
    /// Instante da confirmação da seleção.
    armed: Option<Instant>,
    /// Medições posteriores à confirmação.
    samples: Vec<Sample>,
    /// Primeiro quadro limpo, e não enegrecido, recebido depois de destruir a janela.
    clean: Option<(u128, Arc<Frame>)>,
    /// Instante em que o compositor confirmou a superfície transparente.
    presented: Option<u128>,
    /// Pede o encerramento da thread do `PipeWire`.
    quit: bool,
    /// Último erro de quadro ou conexão.
    error: Option<String>,
}

impl Shared {
    /// Registra um quadro novo e, se armado, mede a contaminação.
    /// Input: `frame` recebido | Output: efeito nos campos `latest`, `samples` e `clean`.
    fn observe(&mut self, frame: Frame) {
        let frame = Arc::new(frame);
        if let (Some(armed), Some(baseline)) = (self.armed, self.baseline.clone()) {
            let millis = armed.elapsed().as_millis();
            let value = contamination(&baseline, &frame, &self.border);
            self.samples.push(Sample {
                millis,
                contamination: value,
            });
            if self.removed
                && self.clean.is_none()
                && value < CLEAN_LIMIT
                && blackened_fraction(&baseline, &frame, &self.inner) < 0.5
            {
                self.clean = Some((millis, frame.clone()));
            }
        }
        self.latest = Some(frame);
    }
}

/// Acessa o estado compartilhado mesmo que outra thread tenha entrado em pânico.
/// Input: `shared` | Output: guarda do mutex.
fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    shared
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Estima quanto da cor do seletor está misturada nos pontos, comparando com o quadro anterior.
/// Input: `baseline`, `frame` e `points` | Output: média de 0 (sem seletor) a 1 (seletor opaco).
fn contamination(baseline: &Frame, frame: &Frame, points: &[Point]) -> f32 {
    let mut total = 0.0;
    let mut count = 0u32;
    for point in points {
        let before = baseline.pixel(*point);
        let now = frame.pixel(*point);
        let mut dot = 0.0;
        let mut length = 0.0;
        for channel in 0..3 {
            let toward = f32::from(MARKER_RGB[channel]) - f32::from(before[channel]);
            dot += (f32::from(now[channel]) - f32::from(before[channel])) * toward;
            length += toward * toward;
        }
        // Onde o desktop já tem a cor do marcador não há o que medir.
        if length > 1000.0 {
            total += (dot / length).clamp(0.0, 1.0);
            count += 1;
        }
    }
    if count == 0 {
        0.0
    } else {
        total / count as f32
    }
}

/// Mede quantos pontos continuam com a mesma cor, para saber se o desktop aparece através do seletor.
/// Input: `baseline`, `frame` e `points` | Output: fração de 0 a 1.
fn unchanged_fraction(baseline: &Frame, frame: &Frame, points: &[Point]) -> f32 {
    let same = points
        .iter()
        .filter(|point| {
            let a = baseline.pixel(**point);
            let b = frame.pixel(**point);
            a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 24)
        })
        .count();
    same as f32 / points.len().max(1) as f32
}

/// Mede quantos pontos viraram preto sem que a referência fosse preta.
/// Input: `baseline`, `frame` e `points` | Output: fração de 0 a 1.
fn blackened_fraction(baseline: &Frame, frame: &Frame, points: &[Point]) -> f32 {
    let black = |color: [u8; 3]| color.iter().all(|channel| *channel < 8);
    let turned = points
        .iter()
        .filter(|point| black(frame.pixel(**point)) && !black(baseline.pixel(**point)))
        .count();
    turned as f32 / points.len().max(1) as f32
}

/// Localiza o seletor no quadro pelo retângulo que envolve os pixels que viraram a cor marcadora.
/// Input: `baseline` e `during` de mesmo tamanho | Output: retângulo em pixels da fonte, se encontrado.
fn locate_marker(baseline: &Frame, during: &Frame) -> Option<Rect> {
    let marker = |rgba: &[u8; 4]| rgba[0] < 15 && rgba[1] > 240 && rgba[2] < 15;
    let width = during.width as usize;
    let mut bounds: Option<(usize, usize, usize, usize)> = None;
    let pairs = during
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(baseline.rgba.as_chunks::<4>().0.iter());
    for (index, (now, before)) in pairs.enumerate() {
        if marker(now) && !marker(before) {
            let (x, y) = (index % width, index / width);
            let (x0, y0, x1, y1) = bounds.unwrap_or((x, y, x, y));
            bounds = Some((x0.min(x), y0.min(y), x1.max(x), y1.max(y)));
        }
    }
    bounds.map(|(x0, y0, x1, y1)| {
        Rect::new(
            x0 as f32,
            y0 as f32,
            (x1 - x0 + 1) as f32,
            (y1 - y0 + 1) as f32,
        )
    })
}

/// Descreve a fonte inteira em coordenadas do seletor, sabendo onde ele aparece no stream.
/// Input: tamanho lógico do seletor, `marker` em pixels e tamanho da fonte | Output: área da fonte.
fn surface_viewport(size: (u32, u32), marker: Rect, source: PixelSize) -> Rect {
    let scale_x = size.0 as f32 / marker.width;
    let scale_y = size.1 as f32 / marker.height;
    Rect::new(
        -marker.x * scale_x,
        -marker.y * scale_y,
        source.width as f32 * scale_x,
        source.height as f32 * scale_y,
    )
}

/// Comprimento de cada traço, e de cada intervalo, do contorno da seleção.
const DASH: u32 = 3;

/// Escala da etiqueta de dimensões.
const GLYPH_SCALE: u32 = 2;

/// Glifos 3x5 dos dígitos e do sinal `x`, uma linha por elemento, bit mais alto à esquerda.
const GLYPHS: [[u8; 5]; 11] = [
    [7, 5, 5, 5, 7],
    [2, 6, 2, 2, 7],
    [7, 1, 7, 4, 7],
    [7, 1, 7, 1, 7],
    [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7],
    [7, 4, 7, 5, 7],
    [7, 1, 1, 1, 1],
    [7, 5, 7, 5, 7],
    [7, 5, 7, 1, 7],
    [0, 5, 2, 5, 0],
];

/// Calcula o tamanho que o recorte terá em pixels da fonte, arredondando para fora.
/// Input: cantos do arrasto em coordenadas lógicas e `scale` | Output: `(largura, altura)`.
fn selection_pixels(start: Point, end: Point, scale: f32) -> (u32, u32) {
    let span = |a: f32, b: f32| ((a.max(b) * scale).ceil() - (a.min(b) * scale).floor()) as u32;
    (span(start.x, end.x), span(start.y, end.y))
}

/// Pinta um retângulo de uma cor, limitado ao buffer.
/// Input: buffer BGRA, `size` do buffer, faixas `x` e `y` e `color` | Output: efeito no buffer.
fn paint(pixels: &mut [u8], size: (u32, u32), x: (u32, u32), y: (u32, u32), color: [u8; 4]) {
    for row in y.0..y.1.min(size.1) {
        for column in x.0..x.1.min(size.0) {
            let start = (row as usize * size.0 as usize + column as usize) * 4;
            if let Some(pixel) = pixels.get_mut(start..start + 4) {
                pixel.copy_from_slice(&color);
            }
        }
    }
}

/// Desenha o contorno branco pontilhado da seleção.
/// Input: buffer BGRA, tamanho do buffer e faixas `x` e `y` da seleção | Output: efeito no buffer.
fn draw_outline(pixels: &mut [u8], size: (u32, u32), x: (u32, u32), y: (u32, u32)) {
    for from in (x.0..=x.1).step_by(2 * DASH as usize) {
        let dash = (from, (from + DASH).min(x.1 + 1));
        paint(pixels, size, dash, (y.0, y.0 + 1), [255; 4]);
        paint(pixels, size, dash, (y.1, y.1 + 1), [255; 4]);
    }
    for from in (y.0..=y.1).step_by(2 * DASH as usize) {
        let dash = (from, (from + DASH).min(y.1 + 1));
        paint(pixels, size, (x.0, x.0 + 1), dash, [255; 4]);
        paint(pixels, size, (x.1, x.1 + 1), dash, [255; 4]);
    }
}

/// Menor e maior ponto de um traçado.
/// Input: traçado não vazio | Output: `(canto mínimo, canto máximo)`.
fn path_bounds(path: &[Point]) -> (Point, Point) {
    let mut min = Point::new(f32::MAX, f32::MAX);
    let mut max = Point::new(f32::MIN, f32::MIN);
    for point in path {
        min = Point::new(min.x.min(point.x), min.y.min(point.y));
        max = Point::new(max.x.max(point.x), max.y.max(point.y));
    }
    (min, max)
}

/// Desenha o traçado do laço em branco pontilhado, fechando o contorno até o ponto inicial.
/// Input: buffer BGRA, tamanho do buffer e vértices | Output: efeito no buffer.
fn draw_path(pixels: &mut [u8], size: (u32, u32), path: &[Point]) {
    let mut step = 0u32;
    let closing = path.first().zip(path.last()).map(|(a, b)| (*b, *a));
    for (from, to) in path
        .windows(2)
        .map(|pair| (pair[0], pair[1]))
        .chain(closing)
    {
        let length = (to.x - from.x).abs().max((to.y - from.y).abs()).ceil() as u32;
        for index in 0..=length {
            let t = if length == 0 {
                0.0
            } else {
                index as f32 / length as f32
            };
            let x = (from.x + (to.x - from.x) * t) as u32;
            let y = (from.y + (to.y - from.y) * t) as u32;
            if (step / DASH).is_multiple_of(2) {
                paint(pixels, size, (x, x + 1), (y, y + 1), [255; 4]);
            }
            step += 1;
        }
    }
}

/// Desenha a etiqueta `LxA` sob o canto inferior direito da seleção, ou acima dele se não couber.
/// Input: buffer BGRA, tamanho do buffer, `corner` da seleção e `dimensions` | Output: efeito no buffer.
fn draw_label(pixels: &mut [u8], size: (u32, u32), corner: (u32, u32), dimensions: (u32, u32)) {
    let text = format!("{}x{}", dimensions.0, dimensions.1);
    let cell = 4 * GLYPH_SCALE;
    let pad = 2 * GLYPH_SCALE;
    let width = text.len() as u32 * cell + 2 * pad - GLYPH_SCALE;
    let height = 5 * GLYPH_SCALE + 2 * pad;
    let left = corner
        .0
        .saturating_sub(width)
        .min(size.0.saturating_sub(width));
    let below = corner.1 + pad;
    let top = if below + height <= size.1 {
        below
    } else {
        corner.1.saturating_sub(height + pad)
    };
    paint(
        pixels,
        size,
        (left, left + width),
        (top, top + height),
        [0, 0, 0, 255],
    );
    for (index, character) in text.chars().enumerate() {
        let glyph = character.to_digit(10).map_or(10, |d| d as usize);
        let x = left + pad + index as u32 * cell;
        for (row, bits) in (0u32..).zip(GLYPHS[glyph]) {
            for column in (0..3).filter(|column| bits & (4 >> column) != 0) {
                let px = x + column * GLYPH_SCALE;
                let py = top + pad + row * GLYPH_SCALE;
                paint(
                    pixels,
                    size,
                    (px, px + GLYPH_SCALE),
                    (py, py + GLYPH_SCALE),
                    [255; 4],
                );
            }
        }
    }
}

/// Gera os pontos de medição em coordenadas lógicas: centro da borda e uma grade interna.
/// Input: tamanho da superfície | Output: `(borda, interior)`.
fn sample_points(width: f32, height: f32) -> (Vec<Point>, Vec<Point>) {
    let inset = BORDER as f32 / 2.0;
    let mut border = Vec::new();
    for step in 1..64 {
        let f = step as f32 / 64.0;
        border.push(Point::new(width * f, inset));
        border.push(Point::new(width * f, height - inset));
        border.push(Point::new(inset, height * f));
        border.push(Point::new(width - inset, height * f));
    }
    let mut inner = Vec::new();
    for row in 3..18 {
        for column in 3..18 {
            inner.push(Point::new(
                width * column as f32 / 20.0,
                height * row as f32 / 20.0,
            ));
        }
    }
    (border, inner)
}

/// Pinta um retângulo opaco da cor marcadora, limitado ao buffer.
/// Input: buffer BGRA, largura, altura e retângulo `[x0, x1) × [y0, y1)` | Output: efeito no buffer.
fn fill(pixels: &mut [u8], width: u32, height: u32, x: (u32, u32), y: (u32, u32)) {
    for row in y.0..y.1.min(height) {
        for column in x.0..x.1.min(width) {
            let start = (row as usize * width as usize + column as usize) * 4;
            if let Some(pixel) = pixels.get_mut(start..start + 4) {
                pixel.copy_from_slice(&MARKER_BGRA);
            }
        }
    }
}

/// Buffers `wl_shm` de uma geometria.
/// Armazena: `file`, `buffers`, `busy` e dimensões | Principais métodos: nenhum (recursos do `App`).
struct Buffers {
    /// Memória compartilhada anônima dos dois buffers.
    file: File,
    /// Buffers alternados.
    buffers: Vec<wl_buffer::WlBuffer>,
    /// Indica os buffers ainda em uso pelo compositor.
    busy: [bool; 2],
    /// Largura em pixels.
    width: u32,
    /// Altura em pixels.
    height: u32,
}

/// Pedido que a seleção ao vivo entrega ao app em vez de um recorte imediato.
/// Armazena: variantes `Delayed`, `Window` e `Record` | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, PartialEq)]
pub enum Handoff {
    /// Área escolhida, a capturar de novo depois da contagem.
    Delayed {
        /// Segundos da contagem.
        delay_secs: u8,
        /// Área em pixels da fonte.
        selection: Selection,
    },
    /// Escolha de janela pelo sistema, com o atraso marcado.
    Window {
        /// Segundos da contagem.
        delay_secs: u8,
    },
    /// Gravação de vídeo do alvo escolhido.
    Record {
        /// O que gravar.
        target: RecordingTarget,
        /// Grava o áudio do sistema.
        with_system_audio: bool,
        /// Grava o microfone.
        with_mic: bool,
        /// Vínculo da fonte do portal, exigido para gravar uma região.
        binding: Option<WaylandSourceBinding>,
    },
}

/// Desfecho da seleção ao vivo usada pelo app.
/// Armazena: variantes `Cancelled`, `Image` e `Handoff` | Principais métodos: nenhum (tipo de dados).
pub enum LiveOutcome {
    /// O usuário desistiu.
    Cancelled,
    /// Recorte já comprovado sem o seletor.
    Image(CapturedImage),
    /// Continuação a cargo do app.
    Handoff(Handoff),
}

/// Estado do seletor nativo.
/// Armazena: objetos Wayland, tamanho, gesto, barra e sinais de saída | Principais métodos: `draw`.
struct App {
    /// Superfície do seletor.
    surface: wl_surface::WlSurface,
    /// Memória compartilhada do compositor.
    shm: wl_shm::WlShm,
    /// Tamanho configurado pelo compositor.
    size: (u32, u32),
    /// Buffers da geometria atual.
    buffers: Option<Buffers>,
    /// Início do arrasto.
    start: Option<Point>,
    /// Posição atual do ponteiro.
    pointer: Point,
    /// Barra de ferramentas, ausente no protótipo de medição.
    bar: Option<LiveBar>,
    /// Botão pressionado, acionado se o ponteiro for solto sobre ele.
    pressed: Option<BarAction>,
    /// Ação da barra que encerra a seleção.
    action: Option<BarAction>,
    /// Pixels da fonte por unidade lógica, medido pelo marcador no stream.
    scale: Option<f32>,
    /// Pede novo desenho.
    dirty: bool,
    /// Seleção confirmada; no laço, a caixa que o contém.
    selection: Option<Rect>,
    /// Contorno do laço em andamento ou confirmado.
    lasso: Vec<Point>,
    /// Indica que a seleção confirmada é o contorno do laço.
    lasso_done: bool,
    /// Cancelamento pedido ou janela fechada.
    cancelled: bool,
    /// Resposta do compositor sobre o último commit com acompanhamento.
    presented: Option<bool>,
}

impl App {
    /// Gesto escolhido na barra; sem barra, retângulo.
    /// Input: `&self` | Output: `ToolMode`.
    fn tool(&self) -> ToolMode {
        self.bar.as_ref().map_or(ToolMode::Rect, |bar| bar.mode)
    }

    /// Aciona o botão da barra se o ponteiro foi solto sobre o mesmo em que foi pressionado.
    /// Input: `&mut self` | Output: atualiza barra, `action`, `cancelled` e `dirty`.
    fn release_on_bar(&mut self) {
        let Some(pressed) = self.pressed.take() else {
            return;
        };
        let Some(bar) = self.bar.as_mut() else {
            return;
        };
        if bar.hit(self.size.0, self.pointer) != Some(Some(pressed)) {
            return;
        }
        match bar.apply(pressed) {
            Some(BarAction::Close) => self.cancelled = true,
            action => self.action = action,
        }
        self.dirty = true;
    }

    /// Desenha a borda e a seleção, ou um quadro totalmente transparente, e faz o commit.
    /// Input: `qh` e `clear` (só transparência) | Output: `true` se houve commit.
    fn draw(&mut self, qh: &QueueHandle<Self>, clear: bool) -> Result<bool, String> {
        let (width, height) = self.size;
        if width == 0 || height == 0 {
            return Ok(false);
        }
        let frame_len = width as usize * height as usize * 4;
        if self
            .buffers
            .as_ref()
            .is_none_or(|b| (b.width, b.height) != self.size)
        {
            let file = create_anonymous_shm_file(frame_len * 2).map_err(|e| e.to_string())?;
            let pool_len = i32::try_from(frame_len * 2).map_err(|e| e.to_string())?;
            let pool = self.shm.create_pool(file.as_fd(), pool_len, qh, ());
            let buffers = (0..2)
                .map(|index| {
                    pool.create_buffer(
                        (frame_len * index) as i32,
                        width as i32,
                        height as i32,
                        width as i32 * 4,
                        wl_shm::Format::Argb8888,
                        qh,
                        index,
                    )
                })
                .collect();
            pool.destroy();
            self.buffers = Some(Buffers {
                file,
                buffers,
                busy: [false; 2],
                width,
                height,
            });
        }
        let tool = self.tool();
        let Some(buffers) = self.buffers.as_mut() else {
            return Ok(false);
        };
        let Some(index) = buffers.busy.iter().position(|busy| !busy) else {
            return Ok(false);
        };
        let mut pixels = vec![0u8; frame_len];
        if !clear {
            let edge = BORDER;
            fill(&mut pixels, width, height, (0, width), (0, edge));
            fill(
                &mut pixels,
                width,
                height,
                (0, width),
                (height - edge, height),
            );
            fill(&mut pixels, width, height, (0, edge), (0, height));
            fill(
                &mut pixels,
                width,
                height,
                (width - edge, width),
                (0, height),
            );
            if tool == ToolMode::Lasso && !self.lasso.is_empty() {
                draw_path(&mut pixels, self.size, &self.lasso);
                let (min, max) = path_bounds(&self.lasso);
                if let Some(scale) = self.scale {
                    let dimensions = selection_pixels(min, max, scale);
                    draw_label(
                        &mut pixels,
                        self.size,
                        (max.x as u32, max.y as u32),
                        dimensions,
                    );
                }
            } else if let Some(start) = self.start {
                let end = self.pointer;
                let x = (start.x.min(end.x) as u32, start.x.max(end.x) as u32);
                let y = (start.y.min(end.y) as u32, start.y.max(end.y) as u32);
                draw_outline(&mut pixels, self.size, x, y);
                // Sem a escala medida não se mostra um número que pode estar errado.
                if let Some(scale) = self.scale {
                    let dimensions = selection_pixels(start, end, scale);
                    draw_label(&mut pixels, self.size, (x.1, y.1), dimensions);
                }
            } else if let Some(bar) = &self.bar {
                // Some ao começar o arrasto, para não encobrir a área desejada.
                bar.draw(&mut pixels, self.size)?;
            }
        }
        buffers
            .file
            .write_all_at(&pixels, (frame_len * index) as u64)
            .map_err(|e| e.to_string())?;
        buffers.busy[index] = true;
        self.surface.attach(Some(&buffers.buffers[index]), 0, 0);
        self.surface
            .damage_buffer(0, 0, width as i32, height as i32);
        self.surface.commit();
        Ok(true)
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for App {
    /// Ignora mudanças no registro durante o protótipo.
    /// Input: evento do registro | Output: nenhum.
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(App: ignore wl_compositor::WlCompositor);
delegate_noop!(App: ignore wl_shm::WlShm);
delegate_noop!(App: ignore wl_shm_pool::WlShmPool);
delegate_noop!(App: ignore wl_surface::WlSurface);
delegate_noop!(App: ignore wp_presentation::WpPresentation);

impl Dispatch<wl_buffer::WlBuffer, usize> for App {
    /// Libera o buffer devolvido pelo compositor.
    /// Input: `Release` e índice | Output: atualiza `busy`.
    fn event(
        state: &mut Self,
        buffer: &wl_buffer::WlBuffer,
        event: wl_buffer::Event,
        index: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let (wl_buffer::Event::Release, Some(buffers)) = (event, state.buffers.as_mut()) {
            if buffers.buffers.get(*index) == Some(buffer) {
                buffers.busy[*index] = false;
            }
        }
    }
}

impl Dispatch<xdg_wm_base::XdgWmBase, ()> for App {
    /// Responde ao `ping` do compositor.
    /// Input: evento `Ping` | Output: envia `pong`.
    fn event(
        _: &mut Self,
        base: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            base.pong(serial);
        }
    }
}

impl Dispatch<xdg_surface::XdgSurface, ()> for App {
    /// Confirma a configuração e pede o desenho.
    /// Input: evento `Configure` | Output: marca `dirty`.
    fn event(
        state: &mut Self,
        surface: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            surface.ack_configure(serial);
            state.dirty = true;
        }
    }
}

impl Dispatch<xdg_toplevel::XdgToplevel, ()> for App {
    /// Guarda o tamanho escolhido pelo compositor e o pedido de fechamento.
    /// Input: eventos da janela | Output: atualiza `size` e `cancelled`.
    fn event(
        state: &mut Self,
        _: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_toplevel::Event::Configure { width, height, .. } if width > 0 && height > 0 => {
                state.size = (width as u32, height as u32);
            }
            xdg_toplevel::Event::Close => state.cancelled = true,
            _ => {}
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for App {
    /// Obtém ponteiro e teclado quando anunciados.
    /// Input: capacidades do assento | Output: cria os objetos de entrada.
    fn event(
        _: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(capabilities),
        } = event
        {
            if capabilities.contains(wl_seat::Capability::Pointer) {
                seat.get_pointer(qh, ());
            }
            if capabilities.contains(wl_seat::Capability::Keyboard) {
                seat.get_keyboard(qh, ());
            }
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for App {
    /// Conduz o arrasto da seleção; o botão direito cancela.
    /// Input: eventos do ponteiro | Output: atualiza gesto, seleção e `dirty`.
    fn event(
        state: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Enter {
                surface_x,
                surface_y,
                ..
            }
            | wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                state.pointer = Point::new(surface_x as f32, surface_y as f32);
                if state.start.is_some() && state.tool() == ToolMode::Lasso {
                    let moved = state.lasso.last().is_none_or(|last| {
                        (last.x - state.pointer.x).abs() + (last.y - state.pointer.y).abs() >= 2.0
                    });
                    if moved {
                        state.lasso.push(state.pointer);
                    }
                }
                state.dirty |= state.start.is_some();
            }
            wl_pointer::Event::Button {
                button,
                state: WEnum::Value(action),
                ..
            } => {
                // 0x110 é o botão esquerdo e 0x111 o direito (códigos evdev).
                if button == 0x111 {
                    state.cancelled = true;
                } else if button == 0x110 && action == wl_pointer::ButtonState::Pressed {
                    let hit = state
                        .bar
                        .as_ref()
                        .filter(|_| state.start.is_none())
                        .and_then(|bar| bar.hit(state.size.0, state.pointer));
                    match hit {
                        Some(button) => state.pressed = button,
                        None => {
                            state.start = Some(state.pointer);
                            state.lasso = vec![state.pointer];
                            state.dirty = true;
                        }
                    }
                } else if button == 0x110 {
                    if let (Some(_), ToolMode::Lasso) = (state.start, state.tool()) {
                        let (min, max) = path_bounds(&state.lasso);
                        if state.lasso.len() >= 3 && max.x - min.x >= 2.0 && max.y - min.y >= 2.0 {
                            state.selection =
                                Some(Rect::new(min.x, min.y, max.x - min.x, max.y - min.y));
                            state.lasso_done = true;
                        } else {
                            state.start = None;
                            state.lasso.clear();
                            state.dirty = true;
                        }
                    } else if let Some(start) = state.start {
                        let end = state.pointer;
                        let rect = Rect::new(start.x, start.y, end.x - start.x, end.y - start.y)
                            .normalized();
                        if rect.width >= 2.0 && rect.height >= 2.0 {
                            state.selection = Some(rect);
                        } else {
                            state.start = None;
                            state.dirty = true;
                        }
                    } else {
                        state.release_on_bar();
                    }
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for App {
    /// Cancela com `Esc`.
    /// Input: eventos do teclado | Output: atualiza `cancelled`.
    fn event(
        state: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // Tecla 1 no evdev é `Esc`.
        if let wl_keyboard::Event::Key { key: 1, .. } = event {
            state.cancelled = true;
        }
    }
}

impl Dispatch<wp_presentation_feedback::WpPresentationFeedback, ()> for App {
    /// Registra se o compositor apresentou o commit acompanhado.
    /// Input: evento de apresentação | Output: atualiza `presented`.
    fn event(
        state: &mut Self,
        _: &wp_presentation_feedback::WpPresentationFeedback,
        event: wp_presentation_feedback::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wp_presentation_feedback::Event::Presented { .. } => state.presented = Some(true),
            wp_presentation_feedback::Event::Discarded => state.presented = Some(false),
            _ => {}
        }
    }
}

/// Consome o stream do portal, entregando cada quadro válido ao estado compartilhado.
/// Input: descritor do `PipeWire`, nó e `shared` | Output: `Ok(())` ao receber `quit`.
fn stream_frames(fd: OwnedFd, node_id: u32, shared: Arc<Mutex<Shared>>) -> Result<(), String> {
    pw::init();
    let mainloop = pw::main_loop::MainLoop::new(None).map_err(|e| e.to_string())?;
    let context = pw::context::Context::new(&mainloop).map_err(|e| e.to_string())?;
    let core = context.connect_fd(fd, None).map_err(|e| e.to_string())?;
    let stream = pw::stream::Stream::new(
        &core,
        "lx-snippingtool-live-prototype",
        pw::properties::properties! {
            *pw::keys::MEDIA_TYPE => "Video",
            *pw::keys::MEDIA_CATEGORY => "Capture",
            *pw::keys::MEDIA_ROLE => "Screen",
        },
    )
    .map_err(|e| e.to_string())?;

    let weak = mainloop.downgrade();
    let watched = shared.clone();
    let timer = mainloop.loop_().add_timer(move |_| {
        if lock(&watched).quit {
            if let Some(mainloop) = weak.upgrade() {
                mainloop.quit();
            }
        }
    });
    let _ = timer.update_timer(
        Some(Duration::from_millis(20)),
        Some(Duration::from_millis(20)),
    );

    let _listener = stream
        .add_local_listener_with_user_data(None::<spa::param::video::VideoInfoRaw>)
        .param_changed(|_, format, id, param| {
            let Some(param) = param else { return };
            if id != spa::param::ParamType::Format.as_raw() {
                return;
            }
            let mut info = spa::param::video::VideoInfoRaw::new();
            if info.parse(param).is_ok() {
                *format = Some(info);
            }
        })
        .process(move |stream, format| {
            let (Some(mut buffer), Some(format)) = (stream.dequeue_buffer(), *format) else {
                return;
            };
            let Some(data) = buffer.datas_mut().first_mut() else {
                return;
            };
            let invalid = data.type_() == spa::buffer::DataType::Invalid;
            let chunk = data.chunk();
            let corrupted = chunk.flags().contains(spa::buffer::ChunkFlags::CORRUPTED);
            let (offset, size, stride) = (chunk.offset(), chunk.size(), chunk.stride());
            let Some(mapped) = data.data() else { return };
            let (width, height) = (format.size().width, format.size().height);
            let converted = extract_and_convert_spa_frame(
                format.format(),
                mapped,
                invalid,
                corrupted,
                offset,
                size,
                stride,
                width,
                height,
            );
            let mut state = lock(&shared);
            match converted {
                Ok(rgba) => state.observe(Frame {
                    rgba,
                    width,
                    height,
                }),
                Err(err) => state.error = Some(err),
            }
        })
        .register()
        .map_err(|e| e.to_string())?;

    let bytes = screen_format_pod(false).map_err(|e| e.to_string())?;
    let mut params = [Pod::from_bytes(&bytes).ok_or("pod SPA inválido")?];
    stream
        .connect(
            spa::utils::Direction::Input,
            Some(node_id),
            pw::stream::StreamFlags::AUTOCONNECT | pw::stream::StreamFlags::MAP_BUFFERS,
            &mut params,
        )
        .map_err(|e| e.to_string())?;
    mainloop.run();
    Ok(())
}

/// Resultado de um ciclo do protótipo.
/// Armazena: `text`, `image`, `handoff` e `cancelled` | Principais métodos: nenhum (tipo de dados).
struct Report {
    /// Relatório legível, sem conteúdo da tela.
    text: String,
    /// Recorte do primeiro quadro limpo.
    image: Option<CapturedImage>,
    /// Continuação a cargo do app.
    handoff: Option<Handoff>,
    /// Indica que o usuário desistiu da seleção.
    cancelled: bool,
}

/// Aguarda o primeiro quadro do stream e devolve o mais recente depois de estabilizar.
/// Input: `shared` e tempo de acomodação | Output: quadro de referência ou erro após 10 s.
fn wait_baseline(shared: &Mutex<Shared>, settle: Duration) -> Result<Arc<Frame>, String> {
    let deadline = Instant::now() + Duration::from_secs(10);
    while lock(shared).latest.is_none() {
        if Instant::now() > deadline {
            let detail = lock(shared).error.clone().unwrap_or_default();
            return Err(format!("nenhum quadro do ScreenCast em 10 s {detail}"));
        }
        thread::sleep(Duration::from_millis(20));
    }
    // Deixa a animação de fechamento do diálogo do portal terminar antes da referência.
    thread::sleep(settle);
    lock(shared)
        .latest
        .clone()
        .ok_or_else(|| "quadro de referência perdido".to_string())
}

/// Mostra o seletor, mede a retirada e monta o relatório.
/// Input: `shared` com o stream ativo, acomodação e se é o uso do app (com barra, basta o primeiro
/// quadro limpo) | Output: `Report` ou erro.
fn select_and_measure(
    shared: &Mutex<Shared>,
    settle: Duration,
    app_use: bool,
) -> Result<Report, String> {
    let baseline = wait_baseline(shared, settle)?;
    let conn = Connection::connect_to_env().map_err(|e| e.to_string())?;
    let (globals, mut queue) = registry_queue_init::<App>(&conn).map_err(|e| e.to_string())?;
    let qh = queue.handle();
    let compositor: wl_compositor::WlCompositor =
        globals.bind(&qh, 4..=4, ()).map_err(|e| e.to_string())?;
    let shm: wl_shm::WlShm = globals.bind(&qh, 1..=1, ()).map_err(|e| e.to_string())?;
    let base: xdg_wm_base::XdgWmBase = globals.bind(&qh, 1..=1, ()).map_err(|e| e.to_string())?;
    let _seat: wl_seat::WlSeat = globals.bind(&qh, 1..=4, ()).map_err(|e| e.to_string())?;
    let presentation: wp_presentation::WpPresentation = globals
        .bind(&qh, 1..=1, ())
        .map_err(|e| format!("compositor sem wp_presentation: {e}"))?;

    let surface = compositor.create_surface(&qh, ());
    let shell = base.get_xdg_surface(&surface, &qh, ());
    let toplevel = shell.get_toplevel(&qh, ());
    toplevel.set_title("Protótipo de seleção ao vivo".to_string());
    toplevel.set_maximized();
    surface.commit();

    let mut app = App {
        surface: surface.clone(),
        shm,
        size: (0, 0),
        buffers: None,
        start: None,
        pointer: Point::new(0.0, 0.0),
        bar: app_use.then(LiveBar::new),
        pressed: None,
        action: None,
        scale: None,
        dirty: false,
        selection: None,
        lasso: Vec::new(),
        lasso_done: false,
        cancelled: false,
        presented: None,
    };
    while app.selection.is_none() && app.action.is_none() && !app.cancelled {
        queue
            .blocking_dispatch(&mut app)
            .map_err(|e| e.to_string())?;
        if app.start.is_some() && app.scale.is_none() && app.size.0 > 0 {
            let latest = lock(shared).latest.clone();
            app.scale = latest
                .and_then(|frame| locate_marker(&baseline, &frame))
                .map(|marker| marker.width / app.size.0 as f32);
        }
        if app.dirty && app.draw(&qh, false)? {
            app.dirty = false;
        }
    }
    let delay_secs = app.bar.as_ref().map_or(0, |bar| bar.delay_secs);
    let full = app.action == Some(BarAction::Full);
    // Sem área para medir: desistência, janela do sistema ou tela inteira depois da contagem.
    let early = if app.cancelled {
        Some(None)
    } else if app.action == Some(BarAction::Window) {
        Some(Some(Handoff::Window { delay_secs }))
    } else if matches!(
        app.action,
        Some(BarAction::RecordFull | BarAction::RecordWindow)
    ) {
        let bar = app.bar.as_ref();
        Some(Some(Handoff::Record {
            target: if app.action == Some(BarAction::RecordFull) {
                RecordingTarget::Fullscreen
            } else {
                RecordingTarget::Window
            },
            with_system_audio: bar.is_some_and(|b| b.audio),
            with_mic: bar.is_some_and(|b| b.mic),
            binding: None,
        }))
    } else if full && delay_secs > 0 {
        Some(Some(Handoff::Delayed {
            delay_secs,
            selection: Selection::Full,
        }))
    } else {
        None
    };
    if let Some(handoff) = early {
        toplevel.destroy();
        shell.destroy();
        surface.destroy();
        queue.roundtrip(&mut app).map_err(|e| e.to_string())?;
        return Ok(Report {
            text: "seleção encerrada sem medição; nada foi salvo\n".to_string(),
            image: None,
            handoff,
            cancelled: app.cancelled,
        });
    }

    let during = lock(shared).latest.clone().ok_or("sem quadro durante")?;
    let (width, height) = app.size;
    let source = PixelSize {
        width: baseline.width,
        height: baseline.height,
    };
    let Some(marker) = locate_marker(&baseline, &during) else {
        return Ok(Report {
            text: "INCONCLUSIVO: o marcador não apareceu no stream (outro monitor?); \
                   nada foi salvo\n"
                .to_string(),
            image: None,
            handoff: None,
            cancelled: false,
        });
    };
    let transform = ViewportTransform::new(surface_viewport(app.size, marker, source), source)
        .map_err(|e| e.to_string())?;
    let (border, inner) = sample_points(width as f32, height as f32);
    let border: Vec<Point> = border
        .iter()
        .map(|p| transform.local_to_pixel(*p))
        .collect();
    let inner: Vec<Point> = inner.iter().map(|p| transform.local_to_pixel(*p)).collect();
    let visible_marker = contamination(&baseline, &during, &border);
    let see_through = unchanged_fraction(&baseline, &during, &inner);
    let blackened = blackened_fraction(&baseline, &during, &inner);
    let recording = app.tool() == ToolMode::RecordRect;
    let region = match app.selection {
        Some(_) if !full && app.lasso_done => {
            transform.map_path(&app.lasso).map_err(|e| e.to_string())?
        }
        Some(rect) if !full => transform.map_rect(rect).map_err(|e| e.to_string())?,
        _ => transform.full_region(),
    };
    if recording {
        toplevel.destroy();
        shell.destroy();
        surface.destroy();
        queue.roundtrip(&mut app).map_err(|e| e.to_string())?;
        let bar = app.bar.as_ref();
        return Ok(Report {
            text: "área escolhida para gravação\n".to_string(),
            image: None,
            handoff: Some(Handoff::Record {
                target: RecordingTarget::Region {
                    rect: Rect::new(
                        region.x as f32,
                        region.y as f32,
                        region.width as f32,
                        region.height as f32,
                    ),
                    full_width: source.width,
                    full_height: source.height,
                },
                with_system_audio: bar.is_some_and(|b| b.audio),
                with_mic: bar.is_some_and(|b| b.mic),
                binding: None,
            }),
            cancelled: false,
        });
    }
    if delay_secs > 0 {
        toplevel.destroy();
        shell.destroy();
        surface.destroy();
        queue.roundtrip(&mut app).map_err(|e| e.to_string())?;
        let selection = match &region.polygon {
            Some(polygon) => Selection::Lasso(
                polygon
                    .iter()
                    .map(|p| Point::new(p.x + region.x as f32, p.y + region.y as f32))
                    .collect(),
            ),
            None => Selection::Rect(Rect::new(
                region.x as f32,
                region.y as f32,
                region.width as f32,
                region.height as f32,
            )),
        };
        return Ok(Report {
            text: "área escolhida; a captura acontece depois da contagem\n".to_string(),
            image: None,
            handoff: Some(Handoff::Delayed {
                delay_secs,
                selection,
            }),
            cancelled: false,
        });
    }

    {
        let mut state = lock(shared);
        state.baseline = Some(baseline.clone());
        state.border = border;
        state.inner = inner;
        state.armed = Some(Instant::now());
    }
    let armed = Instant::now();
    // Commit transparente com confirmação do compositor antes de destruir a janela.
    let mut committed = false;
    while !committed && armed.elapsed() < Duration::from_secs(1) {
        presentation.feedback(&surface, &qh, ());
        committed = app.draw(&qh, true)?;
        if !committed {
            queue
                .blocking_dispatch(&mut app)
                .map_err(|e| e.to_string())?;
        }
    }
    while committed && app.presented.is_none() && armed.elapsed() < Duration::from_secs(1) {
        queue.roundtrip(&mut app).map_err(|e| e.to_string())?;
        thread::sleep(Duration::from_millis(2));
    }
    if app.presented == Some(true) {
        lock(shared).presented = Some(armed.elapsed().as_millis());
    }
    toplevel.destroy();
    shell.destroy();
    surface.destroy();
    queue.roundtrip(&mut app).map_err(|e| e.to_string())?;
    lock(shared).removed = true;
    let removed_at = Instant::now();
    while removed_at.elapsed() < OBSERVE && !(app_use && lock(shared).clean.is_some()) {
        thread::sleep(Duration::from_millis(10));
    }

    let state = lock(shared);
    let mut text = format!(
        "superfície: {width}x{height} lógicos; stream: {}x{} px\n\
         janela maximizada no stream: x={} y={} {}x{}\n\
         seleção em pixels: x={} y={} {}x{}\n\
         durante o seletor: marcador visível {:.0}% (esperado perto de 100%), \
         desktop inalterado no interior {:.0}% e enegrecido {:.0}% (transparência)\n\
         apresentação do quadro transparente: {}\n",
        baseline.width,
        baseline.height,
        marker.x,
        marker.y,
        marker.width,
        marker.height,
        region.x,
        region.y,
        region.width,
        region.height,
        visible_marker * 100.0,
        see_through * 100.0,
        blackened * 100.0,
        match state.presented {
            Some(ms) => format!("confirmada em {ms} ms"),
            None => "sem confirmação".to_string(),
        },
    );
    let dirty = state
        .samples
        .iter()
        .filter(|s| s.contamination >= CLEAN_LIMIT)
        .count();
    let last_dirty = state
        .samples
        .iter()
        .filter(|s| s.contamination >= CLEAN_LIMIT)
        .map(|s| s.millis)
        .max();
    text.push_str(&format!(
        "quadros após a confirmação: {}; com o seletor: {dirty}; último contaminado: {}\n",
        state.samples.len(),
        last_dirty.map_or("nenhum".to_string(), |ms| format!("{ms} ms")),
    ));
    for sample in state.samples.iter().take(30) {
        text.push_str(&format!(
            "  {:>5} ms  {:>5.1}%\n",
            sample.millis,
            sample.contamination * 100.0
        ));
    }
    let mut image = match &state.clean {
        Some((ms, frame)) => {
            text.push_str(&format!("primeiro quadro limpo aceito: {ms} ms\n"));
            let full = CapturedImage {
                rgba: frame.rgba.clone(),
                width: frame.width,
                height: frame.height,
                outputs: vec![],
            };
            Some(region.extract(&full).map_err(|e| e.to_string())?)
        }
        None => {
            text.push_str("nenhum quadro limpo comprovado; nenhuma imagem salva\n");
            None
        }
    };
    if visible_marker < 0.8 {
        text.push_str(
            "INCONCLUSIVO: o marcador não foi detectado durante o seletor \
             (outro monitor, escala ou janela encoberta)\n",
        );
        // Sem ver o marcador não há como provar que o quadro está limpo.
        image = None;
    }
    Ok(Report {
        text,
        image,
        handoff: None,
        cancelled: false,
    })
}

/// Runtime do seletor ao vivo, mantido pelo processo inteiro: a conexão D-Bus que o `ashpd` guarda
/// em cache lê as respostas nele e ficaria sem leitor se um runtime local fosse descartado.
/// Input: nenhum | Output: runtime compartilhado ou erro de criação.
fn live_runtime() -> Result<&'static tokio::runtime::Runtime, String> {
    static RUNTIME: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
    if let Some(runtime) = RUNTIME.get() {
        return Ok(runtime);
    }
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    Ok(RUNTIME.get_or_init(|| runtime))
}

/// Autoriza a fonte, mantém o stream durante a seleção e encerra a sessão ao terminar.
/// Input: `quick` (uso pelo app: retorna no primeiro quadro limpo) | Output: `Report` ou erro.
fn session_cycle(quick: bool) -> Result<Report, String> {
    let runtime = live_runtime()?;
    let session = runtime
        .block_on(open_screencast_session_with_options(
            SourceType::Monitor,
            CursorMode::Hidden,
        ))
        .map_err(|e| e.to_string())?;
    let shared = Arc::new(Mutex::new(Shared::default()));
    let fd = session.pw_fd.try_clone().map_err(|e| e.to_string())?;
    let node_id = session.node_id;
    // Sem token salvo houve diálogo do portal, cuja animação precisa terminar.
    let settle = if quick && session.had_saved_token {
        Duration::from_millis(300)
    } else {
        Duration::from_millis(1200)
    };
    let worker_state = shared.clone();
    let worker = thread::spawn(move || {
        if let Err(err) = stream_frames(fd, node_id, worker_state.clone()) {
            lock(&worker_state).error = Some(err);
        }
    });

    let mut result = select_and_measure(&shared, settle, quick);
    // A gravação de região precisa saber de qual fonte do portal vieram as coordenadas.
    if let Ok(Report {
        handoff:
            Some(Handoff::Record {
                target:
                    RecordingTarget::Region {
                        full_width,
                        full_height,
                        ..
                    },
                binding,
                ..
            }),
        ..
    }) = result.as_mut()
    {
        *binding = Some(WaylandSourceBinding {
            source_type: session.source_type,
            stream_id: session.stream_id.clone(),
            mapping_id: session.mapping_id.clone(),
            position: session.position,
            logical_size: session.logical_size,
            pixel_width: *full_width,
            pixel_height: *full_height,
        });
    }
    lock(&shared).quit = true;
    let _ = worker.join();
    runtime.block_on(session.close());
    result
}

/// Seleciona uma região sobre o desktop ao vivo para o fluxo normal do app.
/// Input: nenhum | Output: `LiveOutcome`, ou erro sem quadro limpo comprovado.
pub fn capture() -> Result<LiveOutcome, String> {
    let report = session_cycle(true)?;
    if report.cancelled {
        return Ok(LiveOutcome::Cancelled);
    }
    if let Some(handoff) = report.handoff {
        return Ok(LiveOutcome::Handoff(handoff));
    }
    report.image.map(LiveOutcome::Image).ok_or_else(|| {
        format!(
            "não foi possível comprovar um quadro sem o seletor; nada foi capturado.\n{}",
            report.text
        )
    })
}

/// Executa um ciclo de medição: autoriza a fonte, seleciona sobre o desktop e mede a retirada.
/// Input: diretório de saída | Output: grava `relatorio.txt` e `recorte.png` e imprime o relatório.
pub fn run(out_dir: &Path) -> Result<(), String> {
    let report = session_cycle(false)?;
    fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let _ = fs::remove_file(out_dir.join("recorte.png"));
    if let Some(image) = report.image {
        let png = encode_rgba(&image.rgba, image.width, image.height, ExportFormat::Png)
            .map_err(|e| e.to_string())?;
        fs::write(out_dir.join("recorte.png"), png).map_err(|e| e.to_string())?;
    }
    fs::write(out_dir.join("relatorio.txt"), &report.text).map_err(|e| e.to_string())?;
    println!("{}", report.text);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cria um quadro de uma só cor.
    /// Input: cor RGB | Output: `Frame` 8x8.
    fn solid(color: [u8; 3]) -> Frame {
        Frame {
            rgba: [color[0], color[1], color[2], 255].repeat(64),
            width: 8,
            height: 8,
        }
    }

    #[test]
    fn contamination_tracks_how_much_marker_is_blended() {
        let points = [Point::new(1.0, 1.0), Point::new(6.0, 6.0)];
        let base = solid([100, 0, 100]);
        assert_eq!(contamination(&base, &base, &points), 0.0);
        assert!(contamination(&base, &solid(MARKER_RGB), &points) > 0.99);
        let half = contamination(&base, &solid([50, 127, 50]), &points);
        assert!((half - 0.5).abs() < 0.02);
        assert_eq!(unchanged_fraction(&base, &base, &points), 1.0);
        assert_eq!(unchanged_fraction(&base, &solid([9, 9, 9]), &points), 0.0);
        assert_eq!(blackened_fraction(&base, &solid([0, 0, 0]), &points), 1.0);
        assert_eq!(blackened_fraction(&base, &base, &points), 0.0);
    }

    #[test]
    fn marker_position_calibrates_an_offset_window() {
        let baseline = solid([100, 0, 100]);
        let mut during = baseline.clone();
        for (x, y) in [(2usize, 3usize), (7, 3), (2, 7), (7, 7)] {
            let start = (y * 8 + x) * 4;
            during.rgba[start..start + 3].copy_from_slice(&MARKER_RGB);
        }
        let marker = locate_marker(&baseline, &during);
        assert_eq!(marker, Some(Rect::new(2.0, 3.0, 6.0, 5.0)));
        assert_eq!(locate_marker(&baseline, &baseline), None);
        let source = PixelSize {
            width: 8,
            height: 8,
        };
        let viewport = surface_viewport((12, 10), Rect::new(2.0, 3.0, 6.0, 5.0), source);
        assert_eq!(viewport, Rect::new(-4.0, -6.0, 16.0, 16.0));
    }

    #[test]
    fn one_pixel_border_is_located_and_sampled() {
        // Superfície 100x80 exibida a partir de (0, 32) em uma fonte 100x120.
        let (width, height) = (100u32, 80u32);
        let source = PixelSize {
            width: 100,
            height: 120,
        };
        let mut surface = vec![0u8; (width * height * 4) as usize];
        fill(&mut surface, width, height, (0, width), (0, BORDER));
        fill(
            &mut surface,
            width,
            height,
            (0, width),
            (height - BORDER, height),
        );
        fill(&mut surface, width, height, (0, BORDER), (0, height));
        fill(
            &mut surface,
            width,
            height,
            (width - BORDER, width),
            (0, height),
        );
        let baseline = Frame {
            rgba: [100, 0, 100, 255].repeat((source.width * source.height) as usize),
            width: source.width,
            height: source.height,
        };
        let mut during = baseline.clone();
        for row in 0..height {
            for column in 0..width {
                let from = ((row * width + column) * 4) as usize;
                if surface[from + 3] != 0 {
                    let to = (((row + 32) * source.width + column) * 4) as usize;
                    during.rgba[to..to + 3].copy_from_slice(&MARKER_RGB);
                }
            }
        }
        let marker = locate_marker(&baseline, &during);
        assert_eq!(marker, Some(Rect::new(0.0, 32.0, 100.0, 80.0)));
        let viewport = surface_viewport((width, height), Rect::new(0.0, 32.0, 100.0, 80.0), source);
        let transform = ViewportTransform::new(viewport, source);
        assert!(transform.is_ok());
        if let Ok(transform) = transform {
            let (border, _) = sample_points(width as f32, height as f32);
            let border: Vec<Point> = border
                .iter()
                .map(|p| transform.local_to_pixel(*p))
                .collect();
            assert!(contamination(&baseline, &during, &border) > 0.99);
        }
    }

    #[test]
    fn label_shows_source_pixels_and_stays_on_screen() {
        let start = Point::new(10.0, 10.0);
        let end = Point::new(110.0, 60.0);
        assert_eq!(selection_pixels(start, end, 1.0), (100, 50));
        assert_eq!(selection_pixels(end, start, 1.5), (150, 75));

        // Linhas dos pixels pintados em uma superfície 100x60, para o texto `12x3`.
        let painted = |corner| {
            let mut pixels = vec![0u8; 100 * 60 * 4];
            draw_label(&mut pixels, (100, 60), corner, (12, 3));
            pixels
                .iter()
                .enumerate()
                .filter(|(index, value)| index % 4 == 3 && **value != 0)
                .map(|(index, _)| index / 4 / 100)
                .collect::<Vec<usize>>()
        };
        // Cabe abaixo da seleção.
        assert_eq!(painted((60, 20)).first(), Some(&24));
        // Junto ao rodapé, passa para cima do canto.
        assert!(painted((60, 58)).last().is_some_and(|row| *row < 58));
        // Junto à direita continua inteira: 4 caracteres ocupam 38x18.
        assert_eq!(painted((100, 20)).len(), 38 * 18);
    }

    #[test]
    fn lasso_path_is_bounded_and_painted_inside_the_buffer() {
        let path = [
            Point::new(10.0, 20.0),
            Point::new(40.0, 25.0),
            Point::new(25.0, 50.0),
        ];
        let (min, max) = path_bounds(&path);
        assert_eq!((min.x, min.y, max.x, max.y), (10.0, 20.0, 40.0, 50.0));
        let mut pixels = vec![0u8; 60 * 60 * 4];
        draw_path(&mut pixels, (60, 60), &path);
        let painted = pixels.chunks(4).filter(|p| p[3] == 255).count();
        assert!(painted > 30, "o contorno deveria aparecer: {painted}");
        // Só há pixels no retângulo do traçado.
        let outside = (0..60usize)
            .flat_map(|y| (0..60usize).map(move |x| (x, y)))
            .filter(|(x, y)| !(10..=40).contains(x) || !(20..=50).contains(y))
            .any(|(x, y)| pixels[(y * 60 + x) * 4 + 3] != 0);
        assert!(!outside);
    }

    #[test]
    fn selection_outline_is_white_and_dashed() {
        let mut pixels = vec![0u8; 20 * 20 * 4];
        draw_outline(&mut pixels, (20, 20), (2, 14), (2, 14));
        let at = |x: usize, y: usize| pixels[(y * 20 + x) * 4..(y * 20 + x) * 4 + 4].to_vec();
        assert_eq!(at(2, 2), [255; 4]);
        assert_eq!(at(4, 2), [255; 4]);
        assert_eq!(at(5, 2), [0; 4]);
        assert_eq!(at(8, 14), [255; 4]);
        assert_eq!(at(14, 8), [255; 4]);
        assert_eq!(at(8, 8), [0; 4]);
    }
}
