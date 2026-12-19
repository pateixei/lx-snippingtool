# Tarefa 1A.2 — contratos de captura (`lx-snip-core`)

Crie `crates/lx-snip-core/src/capture.rs`, registre `pub mod capture;` em `lib.rs` (atualize o
cabeçalho) e acrescente em `geometry.rs` o método `ViewportTransform::full_region`
(atualize o cabeçalho). Não altere outros módulos, `Cargo.toml` nem os testes.
Os testes de aceite estão em `crates/lx-snip-core/tests/capture_tests.rs` e definem o resultado.
Siga o padrão de documentação do `AGENTS.md`. Nada de I/O, relógio ou threads.

## `geometry.rs`

```rust
/// Região que cobre a fonte inteira, sem polígono.
pub fn full_region(&self) -> PixelRegion;
```

## `capture.rs`

```rust
// Todos: Debug, Clone, PartialEq; Copy e Eq quando os campos permitirem.
pub struct AttemptId(pub u64);              // também Hash, PartialOrd, Ord
pub enum CaptureTiming { Auto, Live, Frozen }
pub enum EffectiveTiming { Live, Frozen }
pub enum FallbackReason { Unsupported, NotValidated }
pub struct LiveSupport { pub supported: bool, pub validated: bool }
pub struct TimingDecision {
    pub effective: EffectiveTiming,
    pub reason: Option<FallbackReason>,
    pub needs_consent: bool,
}
impl CaptureTiming { pub fn decide(self, support: LiveSupport) -> TimingDecision; }

pub enum Selection { Rect(Rect), Lasso(Vec<Point>), Window(u64), Full }
impl Selection {
    /// `Ok(None)` para `Window`, cujos limites pertencem ao backend.
    pub fn to_pixel_region(&self, transform: &ViewportTransform)
        -> Result<Option<PixelRegion>, GeometryError>;
}

pub struct SurfaceSet { /* privado */ }
impl SurfaceSet {
    pub fn new(ids: impl IntoIterator<Item = u64>) -> Self;
    pub fn ack(&mut self, id: u64) -> bool; // true só na primeira confirmação de um id esperado
    pub fn pending(&self) -> usize;
    pub fn is_retired(&self) -> bool;       // nenhum id pendente
}

pub struct FrameStamp { pub generation: u64, pub sequence: u64 }
pub struct RetirementReceipt { pub generation: u64, pub armed_sequence: u64, pub presented: bool }
pub enum FrameDecision { Stale, Eligible, Uncertain }
impl RetirementReceipt { pub fn classify(&self, stamp: FrameStamp) -> FrameDecision; }

#[derive(thiserror::Error)]
pub enum CaptureFailure {
    Cancelled, Denied, Unsupported, SourceChanged, StreamClosed, UncertainFrame, TimedOut,
    Backend(String),
}
```

## Regras

- `decide`: `Frozen` → `Frozen`, sem motivo. `Auto` → `Live` só se `supported && validated`;
  senão `Frozen` com `Unsupported` (se não suportado) ou `NotValidated`, sem consentimento.
  `Live` → `Live` se `supported`; senão `Frozen`, `Unsupported`, `needs_consent = true`.
- `classify`: geração diferente ou `sequence <= armed_sequence` → `Stale`; senão, sem
  `presented` → `Uncertain`; senão `Eligible`.
- `SurfaceSet::new` ignora ids repetidos.
