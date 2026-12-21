//! Módulo: `live_bar`
//! Objetivos: Barra de ferramentas da seleção ao vivo, desenhada como SVG (mesmos ícones do seletor
//! congelado) em um buffer da superfície Wayland nativa: disposição, clique e atraso.
//! Principais itens: `BarAction`, `ToolMode`, `LiveBar`
//! Última alteração: 2026-12-20

use std::sync::Arc;

use lx_snip_core::scene::{Point, Rect};
use resvg::{tiny_skia, usvg};

use crate::icons;

/// Margem entre a barra e o topo da superfície.
const TOP: f32 = 12.0;
/// Espaçamento interno e entre botões.
const GAP: f32 = 6.0;
/// Altura dos botões.
const BUTTON: f32 = 32.0;
/// Altura da linha de dica.
const HINT: f32 = 18.0;
/// Largura mínima da barra, para a dica caber.
const MIN_WIDTH: f32 = 470.0;

/// Ação de um botão da barra.
/// Armazena: variantes `Rect`, `Window`, `Full`, `ToggleDelayMenu`, `SetDelay` e `Close` |
/// Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarAction {
    /// Modo retângulo: arraste uma área.
    Rect,
    /// Modo laço: desenhe um contorno livre.
    Lasso,
    /// Escolha de janela pelo sistema.
    Window,
    /// Captura a tela inteira.
    Full,
    /// Abre ou fecha o menu de atraso.
    ToggleDelayMenu,
    /// Marca o atraso, contado depois da seleção.
    SetDelay(u8),
    /// Abre ou fecha o menu de gravação.
    ToggleRecordMenu,
    /// Grava uma área escolhida arrastando.
    RecordRect,
    /// Grava a tela inteira.
    RecordFull,
    /// Grava uma janela escolhida pelo sistema.
    RecordWindow,
    /// Liga ou desliga o áudio do sistema na gravação.
    ToggleAudio,
    /// Liga ou desliga o microfone na gravação.
    ToggleMic,
    /// Cancela a captura.
    Close,
}

/// Gesto que o arrasto na tela executa.
/// Armazena: variantes `Rect`, `Lasso` e `RecordRect` | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolMode {
    /// Arrasto retangular para uma imagem.
    Rect,
    /// Contorno livre para uma imagem.
    Lasso,
    /// Arrasto retangular para um vídeo.
    RecordRect,
}

/// Botão já posicionado.
/// Armazena: área, ação, rótulo, ícone e destaque | Principais métodos: nenhum (tipo de dados).
struct Button {
    area: Rect,
    action: BarAction,
    label: String,
    icon: Option<&'static [u8]>,
    active: bool,
}

/// Estado e desenho da barra da seleção ao vivo.
/// Armazena: gesto, atraso, menus, áudio da gravação e fontes do sistema | Principais métodos: `hit`, `apply`, `draw`.
pub struct LiveBar {
    /// Segundos contados depois da seleção.
    pub delay_secs: u8,
    /// Indica o menu de atraso aberto.
    pub menu: bool,
    /// Gesto do arrasto.
    pub mode: ToolMode,
    /// Indica o menu de gravação aberto.
    pub record_menu: bool,
    /// Grava o áudio do sistema.
    pub audio: bool,
    /// Grava o microfone.
    pub mic: bool,
    fonts: Arc<usvg::fontdb::Database>,
}

impl LiveBar {
    /// Cria a barra sem atraso, carregando as fontes do sistema uma única vez.
    /// Input: nenhum | Output: `LiveBar`.
    pub fn new() -> Self {
        let mut fonts = usvg::fontdb::Database::new();
        fonts.load_system_fonts();
        Self {
            delay_secs: 0,
            menu: false,
            mode: ToolMode::Rect,
            record_menu: false,
            audio: true,
            mic: false,
            fonts: Arc::new(fonts),
        }
    }

    /// Posiciona a barra no centro do topo e seus botões.
    /// Input: largura da superfície | Output: área da barra e botões.
    fn layout(&self, surface_width: u32) -> (Rect, Vec<Button>) {
        let delay_label = match self.delay_secs {
            0 => "Atrasar".to_string(),
            secs => format!("Atrasar: {secs} s"),
        };
        let button = |width: f32, action, label: &str, icon, active| Button {
            area: Rect::new(0.0, 0.0, width, BUTTON),
            action,
            label: label.to_string(),
            icon,
            active,
        };
        let rect_mode = |mode| self.mode == mode;
        let mut rows = vec![vec![
            button(
                112.0,
                BarAction::Rect,
                "Retângulo",
                Some(icons::ICON_RECT),
                rect_mode(ToolMode::Rect),
            ),
            button(
                84.0,
                BarAction::Lasso,
                "Laço",
                Some(icons::ICON_FREEFORM),
                rect_mode(ToolMode::Lasso),
            ),
            button(
                98.0,
                BarAction::Window,
                "Janela…",
                Some(icons::ICON_WINDOW),
                false,
            ),
            button(
                122.0,
                BarAction::Full,
                "Tela inteira",
                Some(icons::ICON_FULLSCREEN),
                false,
            ),
            button(
                140.0,
                BarAction::ToggleDelayMenu,
                &delay_label,
                Some(icons::ICON_DELAY),
                self.menu,
            ),
            button(
                124.0,
                BarAction::ToggleRecordMenu,
                "Gravar tela",
                Some(icons::ICON_RECORD),
                self.record_menu || rect_mode(ToolMode::RecordRect),
            ),
            button(34.0, BarAction::Close, "", Some(icons::ICON_CLOSE), false),
        ]];
        if self.menu {
            rows.push(
                [(0, "Sem atraso"), (3, "3 s"), (5, "5 s"), (10, "10 s")]
                    .into_iter()
                    .map(|(secs, label)| {
                        let width = if secs == 0 { 96.0 } else { 52.0 };
                        let active = self.delay_secs == secs;
                        button(width, BarAction::SetDelay(secs), label, None, active)
                    })
                    .collect(),
            );
        } else if self.record_menu {
            rows.push(vec![
                button(110.0, BarAction::RecordFull, "Tela inteira", None, false),
                button(96.0, BarAction::RecordWindow, "Janela…", None, false),
                button(96.0, BarAction::RecordRect, "Retângulo", None, false),
                button(
                    122.0,
                    BarAction::ToggleAudio,
                    "Som do sistema",
                    None,
                    self.audio,
                ),
                button(100.0, BarAction::ToggleMic, "Microfone", None, self.mic),
            ]);
        }
        let row_width =
            |row: &Vec<Button>| row.iter().map(|b| b.area.width + GAP).sum::<f32>() - GAP;
        let width = rows.iter().map(row_width).fold(MIN_WIDTH, f32::max) + 2.0 * GAP;
        let height = rows.len() as f32 * (BUTTON + GAP) + HINT + 2.0 * GAP;
        let left = ((surface_width as f32 - width) / 2.0).max(0.0).floor();
        let pill = Rect::new(left, TOP, width, height);
        let mut buttons = Vec::new();
        for (index, row) in rows.into_iter().enumerate() {
            let mut x = (left + (width - row_width(&row)) / 2.0).floor();
            let y = TOP + GAP + index as f32 * (BUTTON + GAP);
            for mut button in row {
                button.area.x = x;
                button.area.y = y;
                x += button.area.width + GAP;
                buttons.push(button);
            }
        }
        (pill, buttons)
    }

    /// Diz o que há sob o ponteiro.
    /// Input: largura da superfície e ponto | Output: `None` fora da barra, `Some(None)` na barra
    /// fora dos botões e `Some(Some(ação))` sobre um botão.
    pub fn hit(&self, surface_width: u32, point: Point) -> Option<Option<BarAction>> {
        let (pill, buttons) = self.layout(surface_width);
        pill.contains(point).then(|| {
            buttons
                .iter()
                .find(|button| button.area.contains(point))
                .map(|button| button.action)
        })
    }

    /// Aplica as ações que só mudam a própria barra.
    /// Input: ação | Output: `Some` quando a ação precisa sair da barra (janela, tela ou fechar).
    pub fn apply(&mut self, action: BarAction) -> Option<BarAction> {
        match action {
            BarAction::Rect | BarAction::Lasso => {
                self.mode = if action == BarAction::Rect {
                    ToolMode::Rect
                } else {
                    ToolMode::Lasso
                };
                self.menu = false;
                self.record_menu = false;
            }
            BarAction::ToggleDelayMenu => {
                self.menu = !self.menu;
                self.record_menu = false;
            }
            BarAction::ToggleRecordMenu => {
                self.record_menu = !self.record_menu;
                self.menu = false;
            }
            BarAction::RecordRect => {
                self.mode = ToolMode::RecordRect;
                self.record_menu = false;
            }
            BarAction::ToggleAudio => self.audio = !self.audio,
            BarAction::ToggleMic => self.mic = !self.mic,
            BarAction::SetDelay(secs) => {
                self.delay_secs = secs;
                self.menu = false;
            }
            BarAction::Window
            | BarAction::Full
            | BarAction::RecordFull
            | BarAction::RecordWindow
            | BarAction::Close => return Some(action),
        }
        None
    }

    /// Frase que explica o próximo gesto.
    /// Input: `&self` | Output: texto da dica.
    fn hint(&self) -> String {
        if self.menu {
            "A contagem começa depois que você escolher o que capturar".to_string()
        } else if self.record_menu {
            "Escolha o que gravar".to_string()
        } else if self.mode == ToolMode::RecordRect {
            "Arraste a área a gravar · Esc cancela".to_string()
        } else if self.mode == ToolMode::Lasso {
            if self.delay_secs > 0 {
                format!(
                    "Desenhe o contorno · captura {} s depois · Esc cancela",
                    self.delay_secs
                )
            } else {
                "Desenhe o contorno · Esc cancela".to_string()
            }
        } else if self.delay_secs > 0 {
            format!(
                "Arraste para selecionar · captura {} s depois · Esc cancela",
                self.delay_secs
            )
        } else {
            "Arraste para selecionar · Esc cancela".to_string()
        }
    }

    /// Monta o SVG da barra, em coordenadas da superfície.
    /// Input: largura da superfície | Output: área da barra e documento SVG do tamanho dela.
    fn svg(&self, surface_width: u32) -> (Rect, String) {
        let (pill, buttons) = self.layout(surface_width);
        let (w, h) = (pill.width, pill.height);
        let mut svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" font-family="Ubuntu, Cantarell, 'Noto Sans', 'DejaVu Sans'" font-size="13"><rect x="0.5" y="0.5" width="{}" height="{}" rx="10" fill="#2a2a2e" fill-opacity="0.96" stroke="#484850"/>"##,
            w - 1.0,
            h - 1.0
        );
        for button in &buttons {
            let (x, y) = (button.area.x - pill.x, button.area.y - pill.y);
            let width = button.area.width;
            if button.active {
                svg.push_str(&format!(
                    r##"<rect x="{x}" y="{y}" width="{width}" height="{BUTTON}" rx="6" fill="#3584e4"/>"##
                ));
            }
            let mut text_x = x + width / 2.0;
            if let Some(icon) = button.icon {
                let icon_x = if button.label.is_empty() {
                    x + (width - 14.0) / 2.0
                } else {
                    text_x += 9.0;
                    x + 10.0
                };
                let placed = format!(
                    r##"<svg x="{icon_x}" y="{}" width="14" height="14" "##,
                    y + (BUTTON - 14.0) / 2.0
                );
                svg.push_str(
                    &String::from_utf8_lossy(icon)
                        .replacen("<svg ", &placed, 1)
                        .replace("currentColor", "#f0f0f4"),
                );
            }
            if !button.label.is_empty() {
                svg.push_str(&format!(
                    r##"<text x="{text_x}" y="{}" text-anchor="middle" fill="#f0f0f4">{}</text>"##,
                    y + BUTTON / 2.0 + 4.5,
                    button.label
                ));
            }
            if button.action == BarAction::ToggleDelayMenu {
                svg.push_str(
                    &String::from_utf8_lossy(icons::ICON_CHEVRON_DOWN)
                        .replacen(
                            "<svg ",
                            &format!(
                                r##"<svg x="{}" y="{}" width="10" height="10" "##,
                                x + width - 18.0,
                                y + (BUTTON - 10.0) / 2.0
                            ),
                            1,
                        )
                        .replace("currentColor", "#f0f0f4"),
                );
            }
        }
        svg.push_str(&format!(
            r##"<text x="{}" y="{}" text-anchor="middle" font-size="12" fill="#f0f0f4">{}</text></svg>"##,
            w / 2.0,
            h - GAP - 5.0,
            self.hint()
        ));
        (pill, svg)
    }

    /// Desenha a barra sobre um buffer `Argb8888` (BGRA pré-multiplicado).
    /// Input: buffer e tamanho | Output: efeito no buffer, ou erro se o SVG não puder ser desenhado.
    pub fn draw(&self, pixels: &mut [u8], size: (u32, u32)) -> Result<(), String> {
        let (pill, svg) = self.svg(size.0);
        let options = usvg::Options {
            fontdb: self.fonts.clone(),
            ..usvg::Options::default()
        };
        let tree = usvg::Tree::from_str(&svg, &options).map_err(|e| e.to_string())?;
        let mut image = tiny_skia::Pixmap::new(pill.width.ceil() as u32, pill.height.ceil() as u32)
            .ok_or("barra sem tamanho")?;
        resvg::render(&tree, tiny_skia::Transform::identity(), &mut image.as_mut());
        let (left, top) = (pill.x as u32, pill.y as u32);
        for (index, source) in image.data().as_chunks::<4>().0.iter().enumerate() {
            let x = left + index as u32 % image.width();
            let y = top + index as u32 / image.width();
            if source[3] == 0 || x >= size.0 || y >= size.1 {
                continue;
            }
            let start = (y as usize * size.0 as usize + x as usize) * 4;
            if let Some(target) = pixels.get_mut(start..start + 4) {
                target.copy_from_slice(&[source[2], source[1], source[0], source[3]]);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Encontra o centro do botão de uma ação em uma superfície de 1000 px.
    /// Input: barra e ação | Output: ponto no centro do botão.
    fn center(bar: &LiveBar, action: BarAction) -> Point {
        let (_, buttons) = bar.layout(1000);
        let button = buttons.iter().find(|b| b.action == action).unwrap();
        Point::new(
            button.area.x + button.area.width / 2.0,
            button.area.y + button.area.height / 2.0,
        )
    }

    #[test]
    fn delay_is_only_marked_and_other_actions_leave_the_bar() {
        let mut bar = LiveBar::new();
        let toggle = center(&bar, BarAction::ToggleDelayMenu);
        assert_eq!(
            bar.hit(1000, toggle),
            Some(Some(BarAction::ToggleDelayMenu))
        );
        assert_eq!(bar.apply(BarAction::ToggleDelayMenu), None);
        let three = center(&bar, BarAction::SetDelay(3));
        assert_eq!(bar.hit(1000, three), Some(Some(BarAction::SetDelay(3))));
        assert_eq!(bar.apply(BarAction::SetDelay(3)), None);
        assert_eq!((bar.delay_secs, bar.menu), (3, false));
        assert_eq!(bar.apply(BarAction::Full), Some(BarAction::Full));
        assert_eq!(bar.hit(1000, Point::new(500.0, 500.0)), None);
        assert_eq!(bar.hit(1000, Point::new(500.0, TOP + 1.0)), Some(None));
    }

    #[test]
    fn modes_and_record_menu_work_together() {
        let mut bar = LiveBar::new();
        assert_eq!(bar.apply(BarAction::Lasso), None);
        assert_eq!(bar.mode, ToolMode::Lasso);
        assert_eq!(bar.apply(BarAction::ToggleRecordMenu), None);
        assert!(bar.record_menu && !bar.menu);
        let rect = center(&bar, BarAction::RecordRect);
        assert_eq!(bar.hit(1000, rect), Some(Some(BarAction::RecordRect)));
        assert_eq!(bar.apply(BarAction::ToggleMic), None);
        assert!(bar.mic && bar.audio);
        assert_eq!(bar.apply(BarAction::RecordRect), None);
        assert_eq!((bar.mode, bar.record_menu), (ToolMode::RecordRect, false));
        assert_eq!(
            bar.apply(BarAction::RecordFull),
            Some(BarAction::RecordFull)
        );
        assert_eq!(bar.apply(BarAction::ToggleDelayMenu), None);
        assert!(bar.menu && !bar.record_menu);
    }

    #[test]
    fn bar_is_painted_only_inside_its_area() {
        let bar = LiveBar::new();
        let mut pixels = vec![0u8; 1000 * 200 * 4];
        bar.draw(&mut pixels, (1000, 200)).unwrap();
        let (pill, _) = bar.layout(1000);
        let alpha = |x: f32, y: f32| pixels[(y as usize * 1000 + x as usize) * 4 + 3];
        assert!(alpha(pill.x + pill.width / 2.0, pill.y + 3.0) > 200);
        assert_eq!(alpha(pill.x - 2.0, pill.y + 3.0), 0);
        assert_eq!(alpha(500.0, pill.y + pill.height + 2.0), 0);
    }
}
