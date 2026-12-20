# Tarefa 1A.3 — coordenador de captura (`lx-snip-core`)

Crie `crates/lx-snip-core/src/flow.rs` e registre `pub mod flow;` em `lib.rs` (atualize o
cabeçalho). Não altere outros módulos, `Cargo.toml` nem os testes. Os testes de aceite estão em
`crates/lx-snip-core/tests/flow_tests.rs` e, com as regras abaixo, definem o resultado.
Siga o padrão de documentação do `AGENTS.md`. É um redutor puro: sem I/O, relógio ou threads.

## API (derive `Debug, Clone, PartialEq` em todos; `Copy, Eq` quando possível)

```rust
pub struct CaptureRequest {
    pub timing: EffectiveTiming,
    pub delay_secs: u8,
    pub needs_authorization: bool,
    pub direct: bool,          // sem seletor (tela inteira)
}
pub enum Phase { Idle, Preparing, Authorizing, Countdown, Selecting, Retiring, Acquiring, Delivering }
pub enum CaptureEvent {
    Start(CaptureRequest),
    HostReady(AttemptId),
    SourceReady(AttemptId),
    DelayElapsed(AttemptId),
    FrameReady(AttemptId),
    Confirmed { attempt: AttemptId, selection: Selection, surfaces: Vec<u64> },
    DelayConfirmed { attempt: AttemptId, delay_secs: u8, surfaces: Vec<u64> },
    SurfaceRetired { attempt: AttemptId, id: u64 },
    Delivered(AttemptId),
    Failed { attempt: AttemptId, failure: CaptureFailure },
    Cancel,
}
pub enum CaptureEffect {
    Prepare(AttemptId),
    Authorize(AttemptId),
    StartCountdown { attempt: AttemptId, secs: u8 },
    Acquire(AttemptId),
    ShowOverlay(AttemptId),
    RetireAll(AttemptId),
    Release(AttemptId),        // libera superfícies, sessão, imagens e trava
    Deliver { attempt: AttemptId, selection: Selection },
    ReportFailure { attempt: AttemptId, failure: CaptureFailure },
}
#[derive(Default)]
pub struct CaptureCoordinator { /* privado */ }
impl CaptureCoordinator {
    pub fn new() -> Self;
    pub fn phase(&self) -> Phase;
    pub fn attempt(&self) -> Option<AttemptId>; // None em Idle
    pub fn reduce(&mut self, event: CaptureEvent) -> Vec<CaptureEffect>;
}
```

## Regras

- `Start` só vale em `Idle` (ativação dupla é ignorada). Cada tentativa recebe um id maior que o
  anterior, começando em 1. → `Preparing`, `[Prepare]`.
- `Preparing + HostReady`: com `needs_authorization` → `Authorizing`, `[Authorize]`; senão segue
  como "fonte pronta".
- `Authorizing + SourceReady` → fonte pronta.
- Fonte pronta: com `delay_secs > 0` → `Countdown`, `[StartCountdown]`; senão "atraso concluído".
- `Countdown + DelayElapsed` → atraso concluído.
- Atraso concluído: `Frozen` ou `direct` → `Acquiring`, `[Acquire]`; senão (`Live`) →
  `Selecting`, `[ShowOverlay]`.
- `Acquiring + FrameReady`: se já há seleção, ou `direct` (seleção `Full`) → `Delivering`,
  `[Release, Deliver]`; senão (congelado antes do seletor) → `Selecting`, `[ShowOverlay]`.
- `Selecting + Confirmed`: guarda a seleção → `Retiring`, `[RetireAll]`.
- `Selecting + DelayConfirmed`: guarda o novo atraso, descarta qualquer seleção → `Retiring`,
  `[RetireAll]`; após a retirada segue como "fonte pronta".
- `Retiring + SurfaceRetired`: confirma o id. Quando não restar pendência: se for reinício por
  atraso, "fonte pronta"; senão `Frozen` → `Delivering`, `[Release, Deliver]`; `Live` →
  `Acquiring`, `[Acquire]`. Lista `surfaces` vazia faz essa transição na própria confirmação,
  com os efeitos depois de `RetireAll`.
- `Delivering + Delivered` → `Idle`, sem efeitos.
- `Cancel` fora de `Idle` → `Idle`, `[Release]`; em `Delivering` (recursos já liberados), `[]`.
- `Failed` da tentativa atual → `Idle`, `[Release, ReportFailure]`; em `Delivering`,
  só `[ReportFailure]`.
- Evento de outra tentativa, ou que não vale na fase atual, não muda nada e devolve `[]`.

## Ligado ao app: teste no GNOME Wayland (2026-12-19)

Commit `758a094`. O usuário testou a captura congelada com a cópia instalada (atraso no seletor,
recorte no editor, Nova captura e `Esc` na contagem) e tudo funcionou. A barra do seletor foi
considerada confusa: alguns botões disparam a captura na hora e outros só escolhem o modo.
