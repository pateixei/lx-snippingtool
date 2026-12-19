# Tarefa 1A.1 — geometria de seleção (`lx-snip-core`)

Crie `crates/lx-snip-core/src/geometry.rs` e registre `pub mod geometry;` em `lib.rs`
(atualize o cabeçalho de `lib.rs`). Não altere outros módulos, `Cargo.toml` nem os testes.
Os testes de aceite estão em `crates/lx-snip-core/tests/geometry_tests.rs` e definem o resultado.
Siga o padrão de documentação do `AGENTS.md`.

## API pública

```rust
/// Derives: Debug, Clone, Copy, PartialEq, Eq
pub struct PixelSize { pub width: u32, pub height: u32 }

/// Como a imagem da fonte aparece na tela. Derives: Debug, Clone, Copy, PartialEq, Eq, Default
pub enum Rotation { #[default] None, Cw90, Cw180, Cw270 }

/// Derives: Debug, Clone, Copy, PartialEq. Campos privados.
pub struct ViewportTransform { /* viewport: Rect, source: PixelSize, rotation, flip_x */ }

impl ViewportTransform {
    pub fn new(viewport: Rect, source: PixelSize) -> Result<Self, GeometryError>;
    pub fn with_rotation(self, rotation: Rotation) -> Self;
    pub fn with_flip_x(self) -> Self;
    pub fn local_to_pixel(&self, point: Point) -> Point; // sem limitar à fonte
    pub fn pixel_to_local(&self, point: Point) -> Point; // inversa exata da anterior
    pub fn map_rect(&self, rect: Rect) -> Result<PixelRegion, GeometryError>;
    pub fn map_path(&self, path: &[Point]) -> Result<PixelRegion, GeometryError>;
}

/// Derives: Debug, Clone, PartialEq
pub struct PixelRegion {
    pub x: u32, pub y: u32, pub width: u32, pub height: u32,
    /// Vértices relativos à origem da região.
    pub polygon: Option<Vec<Point>>,
}

impl PixelRegion {
    pub fn extract(&self, image: &CapturedImage) -> Result<CapturedImage, GeometryError>;
}

/// Derives: Debug, Clone, Copy, PartialEq, Eq, thiserror::Error
pub enum GeometryError { InvalidExtent, NonFinite, EmptySelection, DegeneratePath, OutOfBounds, BufferMismatch }
```

## Regras

1. `new`: coordenadas não finitas do viewport → `NonFinite`; viewport ou fonte com largura ou
   altura menor ou igual a zero → `InvalidExtent`. O viewport é a área útil em coordenadas locais
   (pode ter deslocamento por letterbox).
2. Conversão: normalize o ponto local para `(u, v)` dentro do viewport; aplique a rotação
   (`None`: `(u, v)`; `Cw90`: `(v, 1-u)`; `Cw180`: `(1-u, 1-v)`; `Cw270`: `(1-v, u)`);
   se `flip_x`, faça `sx = 1 - sx`; multiplique pelas dimensões da fonte. Calcule em `f64`.
3. `map_rect`: aceite largura/altura negativas (arrasto invertido). Entrada não finita →
   `NonFinite`. Converta os quatro cantos, tome mínimo e máximo, use `floor` no mínimo e `ceil`
   no máximo e limite à fonte. Um valor a menos de `0.001` de um inteiro conta como esse inteiro
   (evita crescer um pixel por erro de ponto flutuante). Resultado sem área → `EmptySelection`.
4. `map_path`: ponto não finito → `NonFinite`; menos de três pontos distintos ou área do polígono
   zero → `DegeneratePath`. A região é o retângulo envolvente, com as mesmas regras de `map_rect`;
   `polygon` guarda os pontos convertidos menos a origem da região.
5. `extract`: `image.rgba.len()` deve ser `width * height * 4` (use aritmética verificada) →
   senão `BufferMismatch`; região sem área → `EmptySelection`; região fora da imagem →
   `OutOfBounds`. Devolve os pixels RGBA8 retos, com `outputs` vazio. Com `polygon`, zere os
   quatro canais fora dele (use `tiny_skia::Mask` com `FillRule::EvenOdd` e antialias, zerando
   onde a máscara é `0`, como `crop_captured_selection` em
   `crates/lx-snippingtool/src/overlay.rs`).
