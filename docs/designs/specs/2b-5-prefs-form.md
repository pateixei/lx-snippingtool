# Tarefa 2B.5 — rascunho do formulário de Ajustes (`lx-snip-core::prefs_form`)

Pré-requisito: 2B.1 concluída (`overlay_opacity` e `MAX_OVERLAY_OPACITY` em `config.rs`).

Crie `crates/lx-snip-core/src/prefs_form.rs` e, em `crates/lx-snip-core/src/lib.rs`, adicione
`pub mod prefs_form;` em ordem alfabética, depois de `platform` e antes de `save_plan`/`scene`.
Atualize o `//!` de `lib.rs` (`Última alteração: 2026-12-21`).
Não mude `Cargo.toml` nem outros módulos.
Testes de aceite: `crates/lx-snip-core/tests/prefs_form_tests.rs` (não altere).
Siga o `AGENTS.md`:
- `//!` na linha 1;
- `///` com `Input:`/`Output:` em toda função;
- `///` com `Armazena:` em todo tipo;
- doc em todo item público, inclusive variantes.

Proibido: `.unwrap()`/`.expect()` fora de testes, `unsafe`, `#[allow(...)]`. Só lógica pura:
sem disco e sem relógio. Gravar é com o binário, via `config::save_atomic`.

## Imports esperados

```rust
use std::path::PathBuf;

use crate::config::{AppConfig, ImageFormat, ThemePreference, TimingPreference, MAX_OVERLAY_OPACITY};
use crate::delivery::AfterCapture;
use crate::settings::{file_name_with_extension, FileNameError, Stamp};
```

## Tipos

```rust
/// Uma alteração de um campo do formulário de Ajustes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsEdit {
    Timing(TimingPreference),
    OverlayOpacity(u8),
    AfterCapture(Option<AfterCapture>),
    SaveDir(Option<PathBuf>),
    FileNamePattern(String),
    ImageFormat(ImageFormat),
    JpegQuality(u8),
    Theme(ThemePreference),
    PrivateMode(bool),
    Notify(bool),
}

/// Rascunho editável das preferências; só vira arquivo quando o binário grava `validate`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsDraft {
    saved: AppConfig,    // privado: último valor gravado (ou carregado)
    current: AppConfig,  // privado: valores exibidos no formulário
}
```

## Métodos de `SettingsDraft` (assinaturas exatas)

```rust
pub fn new(saved: AppConfig) -> Self;          // saved = saved; current = saved.clone().sanitized()
pub fn current(&self) -> &AppConfig;
pub fn saved(&self) -> &AppConfig;
pub fn apply(&mut self, edit: SettingsEdit);
pub fn is_dirty(&self) -> bool;                // current != saved
pub fn restore_defaults(&mut self);            // current = AppConfig::default(); saved não muda
pub fn cancel(&mut self);                      // current = saved.clone().sanitized()
pub fn file_name_preview(&self, stamp: &Stamp) -> Result<String, FileNameError>;
pub fn validate(&self, stamp: &Stamp) -> Result<AppConfig, FileNameError>;
pub fn mark_saved(&mut self, saved: AppConfig); // saved = saved.clone(); current = saved
```

Regras de `apply`. Cada edição muda **só** o seu campo em `current`, e os campos que não estão no
formulário (`default_mode`, `history_max_items` etc.) ficam como estão.
- `Timing(t)` → `timing = t`.
- `OverlayOpacity(v)` → `overlay_opacity = v.min(MAX_OVERLAY_OPACITY)`.
- `AfterCapture(a)` → `after_capture = a`.
- `SaveDir(d)` → `Some(p)` com `p.as_os_str().is_empty()` vira `None`; o resto entra sem mudança.
- `FileNamePattern(s)` → `file_name_pattern = s`, **sem aparar nem validar**.
- `ImageFormat(f)` → `image_format = f`.
- `JpegQuality(q)` → `jpeg_quality = q.clamp(1, 100)`.
- `Theme(t)`, `PrivateMode(b)` e `Notify(b)` → atribuição direta (`theme`, `private_mode`,
  `notify`).

`is_dirty` compara `current` com `saved` **sem sanear**. Um `saved` com valores inválidos, como
atraso 7, deixa o rascunho novo já "alterado": gravar corrige o arquivo.

`file_name_preview(stamp)` =
`file_name_with_extension(&current.file_name_pattern, stamp, current.image_format)`.

`validate(stamp)`:
- se `file_name_preview(stamp)` der `Err(e)`, devolva `Err(e)`. Isso bloqueia token desconhecido,
  padrão vazio e padrão que fica vazio depois do saneamento, como `" . "`;
- senão, devolva `Ok(current.clone().sanitized())`;
- `validate` não altera o rascunho.

## Funções e constantes de apresentação (textos exatos, pt-BR)

```rust
pub const TIMING_CHOICES: [TimingPreference; 3] = [Auto, Frozen, Live];
pub const AFTER_CHOICES: [Option<AfterCapture>; 4] = [None, Some(Edit), Some(Copy), Some(CopyEdit)];
pub const THEME_CHOICES: [ThemePreference; 3] = [System, Light, Dark];
pub const FORMAT_CHOICES: [ImageFormat; 2] = [Png, Jpeg];

pub fn timing_label(t: TimingPreference) -> &'static str;
pub fn after_label(a: Option<AfterCapture>) -> &'static str;
pub fn theme_label(t: ThemePreference) -> &'static str;
pub fn format_label(f: ImageFormat) -> &'static str;
pub fn delay_label(secs: u8) -> String;
pub fn describe_file_name_error(err: &FileNameError) -> String;
```

Nas constantes, escreva os caminhos completos (`TimingPreference::Auto` etc.).

| Valor | Texto |
|---|---|
| `TimingPreference::Auto` / `Frozen` / `Live` | `Automático` / `Congelar a tela` / `Ao vivo (experimental)` |
| `None` / `Some(Edit)` / `Some(Copy)` / `Some(CopyEdit)` | `Padrão do ponto de entrada` / `Abrir no editor` / `Copiar` / `Copiar e abrir no editor` |
| `ThemePreference::System` / `Light` / `Dark` | `Seguir o sistema` / `Claro` / `Escuro` |
| `ImageFormat::Png` / `Jpeg` | `PNG` / `JPEG` |
| `delay_label(0)` / `delay_label(n)` | `Sem atraso` / `format!("{n} segundos")` |

`describe_file_name_error`:
- `UnknownToken(t)` →
  `format!("Marcador desconhecido: {{{t}}}. Use {{date}}, {{time}}, {{year}}, {{month}}, {{day}}, {{hour}}, {{minute}} ou {{second}}.")`.
  Para `"foo"`, o texto fica:
  `Marcador desconhecido: {foo}. Use {date}, {time}, {year}, {month}, {day}, {hour}, {minute} ou {second}.`
- `Empty` → `"O nome do arquivo ficou vazio."`.

## Verificação

Rode `scripts/quality-gate.sh --task core` ou, com saída zero:
- `cargo fmt --check`
- `cargo test --workspace`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo doc --workspace --no-deps`
