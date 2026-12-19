//! Módulo: `geometry`
//! Objetivos: Converter coordenadas de seleção locais (área útil com letterbox, rotação e espelhamento) em pixels da fonte, expor a região da fonte inteira e extrair regiões de `CapturedImage`.
//! Principais itens: `PixelSize`, `Rotation`, `ViewportTransform` (`full_region`, `map_rect`, `map_path`), `PixelRegion` e `GeometryError`.
//! Última alteração: 2026-12-19

use thiserror::Error;
use tiny_skia::{FillRule, Mask, PathBuilder, Transform};

use crate::platform::CapturedImage;
use crate::scene::{Point, Rect};

/// Distância máxima de um inteiro que ainda é tratada como esse inteiro ao arredondar bordas.
/// Evita que erros de ponto flutuante façam a região crescer um pixel a mais.
const SNAP_EPSILON: f64 = 0.001;

/// Dimensões de uma imagem em pixels.
/// Armazena: `width` e `height` | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelSize {
    /// Largura da imagem em pixels.
    pub width: u32,
    /// Altura da imagem em pixels.
    pub height: u32,
}

/// Orientação com que a imagem da fonte aparece na tela em relação às coordenadas locais.
/// Armazena: variantes `None`, `Cw90`, `Cw180` e `Cw270` | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Rotation {
    /// Fonte exibida sem rotação.
    #[default]
    None,
    /// Fonte girada 90 graus no sentido horário.
    Cw90,
    /// Fonte girada 180 graus.
    Cw180,
    /// Fonte girada 270 graus no sentido horário (90 graus antihorário).
    Cw270,
}

/// Enumera falhas da conversão de geometria e da extração de regiões.
/// Armazena: variantes `InvalidExtent`, `NonFinite`, `EmptySelection`, `DegeneratePath`, `OutOfBounds` e `BufferMismatch` | Principais métodos: `Display`, `Error`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum GeometryError {
    /// Extensão do viewport ou da fonte menor ou igual a zero.
    #[error("invalid extent: viewport and source must have positive width and height")]
    InvalidExtent,
    /// Coordenada não finita (`NaN`, infinito) informada ao convertor.
    #[error("non-finite coordinate")]
    NonFinite,
    /// Seleção sem área após a conversão ou o recorte.
    #[error("empty selection")]
    EmptySelection,
    /// Traçado de laço livre degenerado: pontos insuficientes, repetidos ou colineares.
    #[error("degenerate path")]
    DegeneratePath,
    /// Região pedida fora dos limites da imagem capturada.
    #[error("region out of bounds")]
    OutOfBounds,
    /// Buffer de pixels incompatível com as dimensões ou máscara não rasterizável.
    #[error("pixel buffer mismatch")]
    BufferMismatch,
}

/// Transformação entre as coordenadas locais do overlay e os pixels da imagem da fonte.
/// Armazena: `viewport` (área útil em coordenadas locais), `source` (dimensões da fonte),
/// `rotation` e `flip_x` (todos privados) | Principais métodos: `new`, `with_rotation`,
/// `with_flip_x`, `local_to_pixel`, `pixel_to_local`, `map_rect` e `map_path`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportTransform {
    /// Área útil da seleção em coordenadas locais (pode ter deslocamento por letterbox).
    viewport: Rect,
    /// Dimensões da imagem da fonte.
    source: PixelSize,
    /// Rotação aplicada à fonte na tela.
    rotation: Rotation,
    /// Indica espelhamento horizontal adicional (imagem da fonte invertida).
    flip_x: bool,
}

impl ViewportTransform {
    /// Cria uma transformação válida a partir do viewport e das dimensões da fonte.
    /// Input: `viewport` (`Rect` em coordenadas locais) e `source` (`PixelSize`) |
    /// Output: `Ok(Self)` ou `Err(GeometryError)` para coordenadas não finitas ou extensões nulas.
    pub fn new(viewport: Rect, source: PixelSize) -> Result<Self, GeometryError> {
        if !viewport.x.is_finite()
            || !viewport.y.is_finite()
            || !viewport.width.is_finite()
            || !viewport.height.is_finite()
        {
            return Err(GeometryError::NonFinite);
        }
        if viewport.width <= 0.0 || viewport.height <= 0.0 {
            return Err(GeometryError::InvalidExtent);
        }
        if source.width == 0 || source.height == 0 {
            return Err(GeometryError::InvalidExtent);
        }
        Ok(Self {
            viewport,
            source,
            rotation: Rotation::None,
            flip_x: false,
        })
    }

    /// Define a rotação da fonte na tela.
    /// Input: `rotation` (`Rotation`) | Output: nova instância com a rotação aplicada.
    pub fn with_rotation(self, rotation: Rotation) -> Self {
        Self { rotation, ..self }
    }

    /// Aplica espelhamento horizontal adicional sobre a origem da fonte.
    /// Input: nenhum (consume `self`) | Output: nova instância espelhada.
    pub fn with_flip_x(self) -> Self {
        Self {
            flip_x: true,
            ..self
        }
    }

    /// Converte um ponto local em coordenadas de pixel da fonte, sem limitar à fonte.
    /// Input: `point` (`Point` em coordenadas locais) | Output: `Point` em pixels da fonte.
    pub fn local_to_pixel(&self, point: Point) -> Point {
        let (x, y) = self.local_to_source(point);
        Point::new(x as f32, y as f32)
    }

    /// Converte um pixel da fonte em coordenada local, invertendo exatamente `local_to_pixel`.
    /// Input: `point` (`Point` em pixels da fonte) | Output: `Point` em coordenadas locais.
    pub fn pixel_to_local(&self, point: Point) -> Point {
        let sx = (point.x as f64) / (self.source.width as f64);
        let sy = (point.y as f64) / (self.source.height as f64);
        let sx = if self.flip_x { 1.0 - sx } else { sx };
        let (u, v) = match self.rotation {
            Rotation::None => (sx, sy),
            Rotation::Cw90 => (1.0 - sy, sx),
            Rotation::Cw180 => (1.0 - sx, 1.0 - sy),
            Rotation::Cw270 => (sy, 1.0 - sx),
        };
        let x = (self.viewport.x as f64) + u * (self.viewport.width as f64);
        let y = (self.viewport.y as f64) + v * (self.viewport.height as f64);
        Point::new(x as f32, y as f32)
    }

    /// Região que cobre a fonte inteira, sem polígono.
    /// Input: nenhum (`&self`) | Output: `PixelRegion` cobrindo toda a imagem da fonte.
    pub fn full_region(&self) -> PixelRegion {
        PixelRegion {
            x: 0,
            y: 0,
            width: self.source.width,
            height: self.source.height,
            polygon: None,
        }
    }

    /// Converte um retângulo local em uma região de pixels, tolerando arrasto invertido.
    /// Input: `rect` (`Rect` local, largura ou altura podem ser negativas) |
    /// Output: `Ok(PixelRegion)` ou erro para entrada não finita ou seleção sem área.
    pub fn map_rect(&self, rect: Rect) -> Result<PixelRegion, GeometryError> {
        if !rect.x.is_finite()
            || !rect.y.is_finite()
            || !rect.width.is_finite()
            || !rect.height.is_finite()
        {
            return Err(GeometryError::NonFinite);
        }
        let normalized = rect.normalized();
        let right = normalized.x + normalized.width;
        let bottom = normalized.y + normalized.height;
        let corners = [
            Point::new(normalized.x, normalized.y),
            Point::new(right, normalized.y),
            Point::new(normalized.x, bottom),
            Point::new(right, bottom),
        ];
        let mapped = self.map_points(&corners);
        self.region_from_points(&mapped)
    }

    /// Converte um traçado de laço livre em uma região de pixels com os vértices locais.
    /// Input: `path` (`&[Point]` em coordenadas locais) |
    /// Output: `Ok(PixelRegion)` com `polygon` ou erro para traçado degenerado/não finito.
    pub fn map_path(&self, path: &[Point]) -> Result<PixelRegion, GeometryError> {
        if path.is_empty() {
            return Err(GeometryError::DegeneratePath);
        }
        for point in path {
            if !point.x.is_finite() || !point.y.is_finite() {
                return Err(GeometryError::NonFinite);
            }
        }
        if distinct_count(path) < 3 {
            return Err(GeometryError::DegeneratePath);
        }
        if polygon_area(path).abs() == 0.0 {
            return Err(GeometryError::DegeneratePath);
        }
        let mapped = self.map_points(path);
        let mut region = self.region_from_points(&mapped)?;
        let origin_x = region.x as f64;
        let origin_y = region.y as f64;
        region.polygon = Some(
            mapped
                .iter()
                .map(|(x, y)| Point::new((*x - origin_x) as f32, (*y - origin_y) as f32))
                .collect(),
        );
        Ok(region)
    }

    /// Normaliza um ponto local para `(u, v)` na unidade do viewport.
    /// Input: `point` (`Point` local) | Output: tupla `(f64, f64)` normalizada.
    fn normalize(&self, point: Point) -> (f64, f64) {
        let u = ((point.x as f64) - (self.viewport.x as f64)) / (self.viewport.width as f64);
        let v = ((point.y as f64) - (self.viewport.y as f64)) / (self.viewport.height as f64);
        (u, v)
    }

    /// Mapeia um ponto local para pixels da fonte calculando tudo em `f64`.
    /// Input: `point` (`Point` local) | Output: tupla `(f64, f64)` em pixels da fonte.
    fn local_to_source(&self, point: Point) -> (f64, f64) {
        let (u, v) = self.normalize(point);
        let (sx, sy) = match self.rotation {
            Rotation::None => (u, v),
            Rotation::Cw90 => (v, 1.0 - u),
            Rotation::Cw180 => (1.0 - u, 1.0 - v),
            Rotation::Cw270 => (1.0 - v, u),
        };
        let sx = if self.flip_x { 1.0 - sx } else { sx };
        (
            sx * (self.source.width as f64),
            sy * (self.source.height as f64),
        )
    }

    /// Converte uma lista de pontos locais em coordenadas de pixel da fonte.
    /// Input: `points` (`&[Point]` locais) | Output: `Vec<(f64, f64)>` na ordem de entrada.
    fn map_points(&self, points: &[Point]) -> Vec<(f64, f64)> {
        points.iter().map(|p| self.local_to_source(*p)).collect()
    }

    /// Deriva a região de pixels a partir dos cantos já convertidos, expandindo para fora.
    /// Input: `mapped` (`&[(f64, f64)]` em pixels da fonte) |
    /// Output: `Ok(PixelRegion)` ou `Err(GeometryError)` quando a região fica sem área.
    fn region_from_points(&self, mapped: &[(f64, f64)]) -> Result<PixelRegion, GeometryError> {
        let max_x = self.source.width as f64;
        let max_y = self.source.height as f64;
        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_corner_x = f64::NEG_INFINITY;
        let mut max_corner_y = f64::NEG_INFINITY;
        for (x, y) in mapped {
            min_x = min_x.min(*x);
            min_y = min_y.min(*y);
            max_corner_x = max_corner_x.max(*x);
            max_corner_y = max_corner_y.max(*y);
        }
        let x0 = lower_edge(min_x, max_x);
        let y0 = lower_edge(min_y, max_y);
        let x1 = upper_edge(max_corner_x, max_x);
        let y1 = upper_edge(max_corner_y, max_y);
        let width = x1 - x0;
        let height = y1 - y0;
        if width == 0 || height == 0 {
            return Err(GeometryError::EmptySelection);
        }
        Ok(PixelRegion {
            x: x0,
            y: y0,
            width,
            height,
            polygon: None,
        })
    }
}

/// Região retangular em pixels da fonte, com polígono opcional relativo à origem.
/// Armazena: `x`, `y`, `width`, `height` e `polygon` (`Option<Vec<Point>>`) |
/// Principais métodos: `extract`.
#[derive(Debug, Clone, PartialEq)]
pub struct PixelRegion {
    /// Coordenada X da borda esquerda da região.
    pub x: u32,
    /// Coordenada Y da borda superior da região.
    pub y: u32,
    /// Largura da região em pixels.
    pub width: u32,
    /// Altura da região em pixels.
    pub height: u32,
    /// Vértices relativos à origem da região.
    pub polygon: Option<Vec<Point>>,
}

impl PixelRegion {
    /// Copia a região de uma imagem capturada, zerando os pixels externos ao polígono.
    /// Input: `image` (`&CapturedImage`) |
    /// Output: `Ok(CapturedImage)` reto com `outputs` vazio ou erro de geometria/buffer.
    pub fn extract(&self, image: &CapturedImage) -> Result<CapturedImage, GeometryError> {
        let expected = (image.width as usize)
            .checked_mul(image.height as usize)
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or(GeometryError::BufferMismatch)?;
        if image.rgba.len() != expected {
            return Err(GeometryError::BufferMismatch);
        }
        if self.width == 0 || self.height == 0 {
            return Err(GeometryError::EmptySelection);
        }
        let end_x = (self.x as usize)
            .checked_add(self.width as usize)
            .ok_or(GeometryError::OutOfBounds)?;
        let end_y = (self.y as usize)
            .checked_add(self.height as usize)
            .ok_or(GeometryError::OutOfBounds)?;
        if end_x > image.width as usize || end_y > image.height as usize {
            return Err(GeometryError::OutOfBounds);
        }

        let row_bytes = (self.width as usize) * 4;
        let stride = (image.width as usize) * 4;
        let mut rgba = vec![0u8; (self.width as usize) * (self.height as usize) * 4];
        for row in 0..(self.height as usize) {
            let src_start = ((self.y as usize) + row) * stride + (self.x as usize) * 4;
            let dst_start = row * row_bytes;
            rgba[dst_start..dst_start + row_bytes]
                .copy_from_slice(&image.rgba[src_start..src_start + row_bytes]);
        }

        if let Some(polygon) = &self.polygon {
            mask_polygon(&mut rgba, self.width, self.height, polygon)?;
        }

        Ok(CapturedImage {
            rgba,
            width: self.width,
            height: self.height,
            outputs: vec![],
        })
    }
}

/// Conta quantos pontos distintos existem em um traçado.
/// Input: `path` (`&[Point]`) | Output: número de pontos distintos (`usize`).
fn distinct_count(path: &[Point]) -> usize {
    path.iter()
        .enumerate()
        .filter(|(index, point)| {
            path[..*index]
                .iter()
                .all(|other| other.x != point.x || other.y != point.y)
        })
        .count()
}

/// Calcula a área orientada do polígono fechado pela fórmula do sapateiro.
/// Input: `path` (`&[Point]`) | Output: área orientada (`f64`).
fn polygon_area(path: &[Point]) -> f64 {
    let mut sum = 0.0;
    for index in 0..path.len() {
        let current = path[index];
        let next = path[(index + 1) % path.len()];
        sum += (current.x as f64) * (next.y as f64) - (next.x as f64) * (current.y as f64);
    }
    sum * 0.5
}

/// Aplica arredondamento de tolerância a uma borda antes de limitar ao intervalo da fonte.
/// Input: `value` (`f64`), `round` (arredondamento a aplicar) e `max` (limite da fonte) |
/// Output: borda convertida como `u32`.
fn edge(value: f64, round: fn(f64) -> f64, max: f64) -> u32 {
    let snapped = if (value - value.round()).abs() < SNAP_EPSILON {
        value.round()
    } else {
        value
    };
    round(snapped).clamp(0.0, max) as u32
}

/// Arredonda a borda mínima de uma região para baixo.
/// Input: `value` (`f64`) e `max` (limite da fonte) | Output: coordenada `u32`.
fn lower_edge(value: f64, max: f64) -> u32 {
    edge(value, f64::floor, max)
}

/// Arredonda a borda máxima de uma região para cima.
/// Input: `value` (`f64`) e `max` (limite da fonte) | Output: coordenada `u32`.
fn upper_edge(value: f64, max: f64) -> u32 {
    edge(value, f64::ceil, max)
}

/// Zera os quatro canais dos pixels externos ao polígono usando uma máscara com antialias.
/// Input: `rgba` (buffer de destino), `width` e `height` da região e `polygon` (vértices locais) |
/// Output: `Ok(())` ou erro quando a máscara não puder ser construída.
fn mask_polygon(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    polygon: &[Point],
) -> Result<(), GeometryError> {
    if polygon.len() < 3 {
        return Err(GeometryError::DegeneratePath);
    }
    let mut builder = PathBuilder::new();
    for (index, point) in polygon.iter().enumerate() {
        if !point.x.is_finite() || !point.y.is_finite() {
            return Err(GeometryError::NonFinite);
        }
        if index == 0 {
            builder.move_to(point.x, point.y);
        } else {
            builder.line_to(point.x, point.y);
        }
    }
    builder.close();
    let path = builder.finish().ok_or(GeometryError::BufferMismatch)?;
    let mut mask = Mask::new(width, height).ok_or(GeometryError::BufferMismatch)?;
    mask.fill_path(&path, FillRule::EvenOdd, true, Transform::identity());
    for (index, alpha) in mask.data().iter().enumerate() {
        if *alpha == 0 {
            let start = index * 4;
            rgba[start] = 0;
            rgba[start + 1] = 0;
            rgba[start + 2] = 0;
            rgba[start + 3] = 0;
        }
    }
    Ok(())
}
