# Tarefa 2B.6 — estado da tela inicial e recentes (`lx-snip-core::home`)

Pré-requisito: 2B.2 concluída (`launch::CaptureCommand`).

Crie `crates/lx-snip-core/src/home.rs` e, em `crates/lx-snip-core/src/lib.rs`, adicione
`pub mod home;` em ordem alfabética, depois de `geometry` e antes de `import`/`launch`. Atualize o
`//!` de `lib.rs` (`Última alteração: 2026-12-21`).
Não mude `Cargo.toml` nem outros módulos.
Testes de aceite: `crates/lx-snip-core/tests/home_tests.rs` (não altere).
Siga o `AGENTS.md`:
- `//!` na linha 1;
- `///` com `Input:`/`Output:` em toda função;
- `///` com `Armazena:` em todo tipo;
- doc em todo item público.

Proibido: `.unwrap()`/`.expect()` fora de testes, `unsafe`, `#[allow(...)]`. Só lógica pura:
`update` emite intenções e não abre janelas, processos nem arquivos. Não marque `update` com
`#[must_use]`: os testes ignoram o retorno de propósito.

## Imports esperados

```rust
use std::path::PathBuf;
use std::time::SystemTime;

use crate::config::{is_valid_delay, AppConfig, CaptureMode};
use crate::launch::CaptureCommand;
use crate::storage::SnipEntry;
```

## API (exata)

```rust
pub const MAX_RECENTS: usize = 8;
pub const HOME_MODES: [CaptureMode; 4] =
    [CaptureMode::Rect, CaptureMode::Freeform, CaptureMode::Window, CaptureMode::Fullscreen];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentItem { pub path: PathBuf, pub label: String }

pub fn age_label(age_secs: u64) -> String;
pub fn recent_items(entries: &[SnipEntry], now: SystemTime, max: usize) -> Vec<RecentItem>;
pub fn mode_label(mode: CaptureMode) -> &'static str;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HomeMessage {
    SelectMode(CaptureMode), SelectDelay(u8), New, Record, OpenFile, Paste,
    OpenRecent(PathBuf), OpenHistory, OpenSettings,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HomeIntent {
    StartCapture(CaptureCommand), PickFile, Paste, OpenEditor(PathBuf), OpenHistory, OpenSettings,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeState {          // campos privados
    mode: CaptureMode,
    delay_secs: u8,
    private_override: Option<bool>,
    private: bool,
    recents: Vec<RecentItem>,
}

impl HomeState {
    pub fn new(config: &AppConfig, private_override: Option<bool>) -> Self;
    pub fn mode(&self) -> CaptureMode;
    pub fn delay_secs(&self) -> u8;
    pub fn is_private(&self) -> bool;
    pub fn recents(&self) -> &[RecentItem];
    pub fn set_recents(&mut self, items: Vec<RecentItem>);
    pub fn config_changed(&mut self, config: &AppConfig);
    pub fn update(&mut self, msg: HomeMessage) -> Option<HomeIntent>;
}
```

## Regras

`age_label(s)`:
- `s < 60` → `"agora há pouco"`;
- `s < 3_600` → `format!("há {} min", s / 60)`;
- `s < 86_400` → `format!("há {} h", s / 3_600)`;
- senão `d = s / 86_400`: `d == 1` → `"há 1 dia"`; outro valor → `format!("há {d} dias")`.

`recent_items(entries, now, max)`:
1. Copie as referências e ordene da mais nova para a mais antiga por `created_at`, com ordenação
   **estável** (`sort_by` com `b.created_at.cmp(&a.created_at)`). Empates mantêm a ordem de
   entrada.
2. Pegue as primeiras `max`.
3. `label = age_label(now.duration_since(created_at).map(|d| d.as_secs()).unwrap_or(0))`. Datas
   no futuro dão `"agora há pouco"`.
4. `RecentItem { path: entry.path.clone(), label }`.

`mode_label`:
- `Rect` → `"Retângulo"`;
- `Freeform` → `"Forma livre"`;
- `Window` → `"Janela"`;
- `Fullscreen` → `"Tela inteira"`;
- `Record` → `"Gravar tela"`.

`HomeState::new(config, private_override)`:
- `mode` = `config.default_mode`, mas `Record` vira `Rect`;
- `delay_secs` = `config.default_delay_secs` se `is_valid_delay`, senão `0`;
- `private_override` é guardado;
- `private = private_override.unwrap_or(config.private_mode)`;
- `recents` começa vazio.

`recents()` devolve `&[]` quando `private`; senão `&self.recents`. `set_recents` sempre guarda a
lista, mesmo no modo privado.

`config_changed(config)` recalcula só `private = private_override.unwrap_or(config.private_mode)`.
Modo e atraso escolhidos pelo usuário **não** mudam.

`update(msg)`:
- `SelectMode(CaptureMode::Record)` → nada muda, `None`;
- `SelectMode(m)` → `mode = m`, `None`;
- `SelectDelay(d)` → se `is_valid_delay(d)`, `delay_secs = d`; `None` em qualquer caso;
- `New` → `Some(StartCapture(CaptureCommand { mode, delay_secs, private: private_override == Some(true) }))`;
- `Record` → `Some(StartCapture(CaptureCommand { mode: CaptureMode::Record, delay_secs: 0, private: private_override == Some(true) }))`.
  O `mode` do estado não muda;
- `OpenFile` → `Some(PickFile)`; `Paste` → `Some(Paste)`; `OpenHistory` → `Some(OpenHistory)`;
  `OpenSettings` → `Some(OpenSettings)`;
- `OpenRecent(p)` → `Some(OpenEditor(p))` **só se** `!private` e `p` estiver em `self.recents`;
  senão `None`.

Repassar `--private` ao processo filho só quando veio da linha de comando
(`private_override == Some(true)`). Quando veio da preferência, o filho lê o próprio
`config.toml`. Documente isso no `///` de `update`.

## Verificação

Rode `scripts/quality-gate.sh --task core` ou, com saída zero:
- `cargo fmt --check`
- `cargo test --workspace`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo doc --workspace --no-deps`
