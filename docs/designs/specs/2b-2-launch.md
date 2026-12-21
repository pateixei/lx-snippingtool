# Tarefa 2B.2 — intenção de lançamento a partir da CLI (`lx-snip-core::launch`)

Crie `crates/lx-snip-core/src/launch.rs` e, em `crates/lx-snip-core/src/lib.rs`, adicione
`pub mod launch;` em ordem alfabética, entre `geometry` e `platform`. Atualize o `//!` de `lib.rs`
(objetivos, principais itens e `Última alteração: 2026-12-21`).
Não mude `Cargo.toml` nem outros módulos.
Testes de aceite: `crates/lx-snip-core/tests/launch_tests.rs` (não altere).
Siga o `AGENTS.md`:
- `//!` na linha 1 do arquivo novo, com Módulo, Objetivos, Principais itens e
  `Última alteração: 2026-12-21`;
- `///` com `Input:`/`Output:` em toda função;
- `///` com `Armazena:` em todo tipo;
- doc em todo item público, inclusive campos e variantes.

Proibido: `.unwrap()`/`.expect()` fora de testes, `unsafe`, `#[allow(...)]`, `todo!`. Só lógica
pura: sem E/S, sem `clap`, sem variáveis de ambiente.

## Imports esperados

```rust
use std::path::PathBuf;

use thiserror::Error;

use crate::config::{is_valid_delay, CaptureMode, TimingPreference};
use crate::delivery::{AfterCapture, EntryPoint};
use crate::settings::{EntryDefaults, LaunchOverrides};
```

`LaunchOverrides` e `EntryDefaults` já existem em `settings.rs`, são `Copy` e têm `Default`.

## Tipos (nomes, derives e campos exatos)

```rust
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LaunchArgs {              // flags da linha de comando já convertidas para o núcleo
    pub mode: Option<CaptureMode>,
    pub delay_secs: Option<u8>,
    pub timing: Option<TimingPreference>,
    pub after: Option<AfterCapture>,
    pub quick: bool,
    pub private: bool,
    pub home: bool,
    pub history: bool,
    pub editor: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchIntent {
    Home,
    History,
    Editor(PathBuf),
    Capture { overrides: LaunchOverrides, entry: EntryDefaults },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchPlan {
    pub intent: LaunchIntent,
    pub private_override: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LaunchError {
    /// `--home` combinado com uma flag incompatível; guarda o nome da flag (ex.: "--mode").
    #[error("--home cannot be combined with {0}")]
    HomeConflict(&'static str),
    /// Atraso fora de 0, 3, 5 ou 10.
    #[error("invalid delay: {0} (use 0, 3, 5 or 10)")]
    InvalidDelay(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureCommand {          // captura disparada pela tela inicial em outro processo
    pub mode: CaptureMode,
    pub delay_secs: u8,
    pub private: bool,
}
```

## Funções

```rust
pub fn plan_launch(args: &LaunchArgs) -> Result<LaunchPlan, LaunchError>;
pub fn parse_delay_arg(raw: &str) -> Result<u8, String>;
pub fn mode_cli_name(mode: CaptureMode) -> &'static str;
pub fn capture_command_args(cmd: &CaptureCommand) -> Vec<String>;
```

### `plan_launch`, em ordem

1. `private_override` = `Some(true)` se `args.private`, senão `None`. Vale para todas as
   intenções.
2. Se `args.home`, procure conflitos **nesta ordem** e devolva
   `Err(LaunchError::HomeConflict(flag))` com o primeiro encontrado:
   1. `editor.is_some()` → `"--editor"`;
   2. `history` → `"--history"`;
   3. `mode.is_some()` → `"--mode"`;
   4. `quick` → `"--quick"`;
   5. `after.is_some()` → `"--after"`;
   6. `timing.is_some()` → `"--timing"`;
   7. `delay_secs.is_some()` → `"--delay"`.

   Sem conflito: `LaunchIntent::Home`. `private` e as demais flags não conflitam.
3. Senão, se `editor` é `Some(p)`: `LaunchIntent::Editor(p.clone())`. O editor vence o histórico
   e ignora as flags de captura, como o `main.rs` atual. `"-"` (stdin) passa sem mudança.
4. Senão, se `history`: `LaunchIntent::History`. O atraso não é validado aqui.
5. Senão (captura):
   - se `delay_secs` é `Some(d)` e `!is_valid_delay(d)`, devolva
     `Err(LaunchError::InvalidDelay(d))`;
   - senão, devolva `LaunchIntent::Capture` com:
     - `overrides = LaunchOverrides { mode, delay_secs, timing, after, private: private_override }`;
     - `entry = EntryDefaults { origin: if quick { EntryPoint::Quick } else { EntryPoint::Window }, ..EntryDefaults::default() }`.

     O ponto de entrada não define modo, atraso, temporização nem destino: ficam `None`.

### `parse_delay_arg` (usada como `value_parser` do `clap` no binário)

- `raw.parse::<u8>()`, sem aparar espaços. Se falhar, ou se o valor não passar em
  `is_valid_delay`, devolva `Err(format!("atraso inválido '{raw}': use 0, 3, 5 ou 10"))`.
- Senão, devolva `Ok(valor)`.
- Exemplos: `"3"` → `Ok(3)`; `"7"` → `Err("atraso inválido '7': use 0, 3, 5 ou 10")`;
  `" 3"`, `""`, `"abc"`, `"300"` e `"-3"` → `Err`.

### `mode_cli_name`

Devolve o nome aceito por `--mode`:
- `Rect` → `"rect"`;
- `Freeform` → `"freeform"`;
- `Window` → `"window"`;
- `Fullscreen` → `"full"`;
- `Record` → `"record"`.

### `capture_command_args`

- Comece com `["--mode", mode_cli_name(cmd.mode)]`.
- Se `cmd.mode != CaptureMode::Record`, acrescente `"--delay"` e `cmd.delay_secs.to_string()`,
  **sempre, inclusive `0`**.
- Se `cmd.private`, acrescente `"--private"`.
- Nunca inclua `--quick`, `--timing` nem `--home`.
- Exemplos:
  - `{Rect, 0, false}` → `["--mode","rect","--delay","0"]`;
  - `{Fullscreen, 10, true}` → `["--mode","full","--delay","10","--private"]`;
  - `{Record, 5, false}` → `["--mode","record"]`.

## Verificação

Rode `scripts/quality-gate.sh --task core` ou, com saída zero:
- `cargo fmt --check`
- `cargo test --workspace`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo doc --workspace --no-deps`

Não altere outros arquivos. Se um teste antigo quebrar, pare e escale.
