# Tarefa 2B.3 — relógio puro, sugestão de salvamento e regras do modo privado (`lx-snip-core::save_plan`)

Crie `crates/lx-snip-core/src/save_plan.rs` e, em `crates/lx-snip-core/src/lib.rs`, adicione
`pub mod save_plan;` em ordem alfabética, depois de `platform` e antes de `scene`. Atualize o `//!`
de `lib.rs` (objetivos, principais itens e `Última alteração: 2026-12-21`).
Não mude `Cargo.toml`, não adicione dependências (nada de `chrono`, `time` ou `jiff`) e não altere
outros módulos.
Testes de aceite: `crates/lx-snip-core/tests/save_plan_tests.rs` (não altere).
Siga o `AGENTS.md`:
- `//!` na linha 1, com `Última alteração: 2026-12-21`;
- `///` com `Input:`/`Output:` em toda função, inclusive privadas;
- `///` com `Armazena:` em todo tipo;
- doc em todo item público.

Proibido: `.unwrap()`/`.expect()` fora de testes (`unwrap_or`, `unwrap_or_else` e `unwrap_or_default`
são permitidos), `unsafe`, `#[allow(...)]`, `todo!`. Só lógica pura: sem relógio, sem disco e sem
variáveis de ambiente. O chamador passa o instante e o predicado `exists`.

## Imports esperados

```rust
use std::path::{Path, PathBuf};

use crate::config::{AppConfig, DEFAULT_FILE_NAME_PATTERN};
use crate::export::ExportFormat;
use crate::settings::{file_name_with_extension, unique_path, Stamp};
```

## API (nomes e assinaturas exatos)

```rust
pub fn stamp_from_unix(unix_secs: i64, utc_offset_secs: i32) -> Stamp;
pub fn parse_utc_offset(raw: &str) -> Option<i32>;
pub fn default_save_dir(pictures_dir: Option<&Path>, home_dir: Option<&Path>) -> Option<PathBuf>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveSuggestion {
    pub dir: Option<PathBuf>,
    pub file_name: String,
}

pub fn suggest_save(
    config: &AppConfig,
    platform_dir: Option<&Path>,
    stamp: &Stamp,
    exists: impl Fn(&Path) -> bool,
) -> SaveSuggestion;

pub fn export_for_chosen_path(
    chosen: &Path,
    config: &AppConfig,
    exists: impl Fn(&Path) -> bool,
) -> (PathBuf, ExportFormat);

pub fn history_write_allowed(requested: bool, private: bool) -> bool;
pub fn recents_visible(private: bool) -> bool;
```

## Regras

### `stamp_from_unix`

1. `local = unix_secs.saturating_add(i64::from(utc_offset_secs))`. Use aritmética saturada: os
   testes passam `i64::MIN`/`i32::MIN` e `i64::MAX`/`i32::MAX` e não pode haver pânico nem
   overflow.
2. `days = local.div_euclid(86_400)` e `secs = local.rem_euclid(86_400)`. Assim os instantes
   antes de 1970 funcionam: `-1` → `1969-12-31 23:59:59`.
3. Data civil pelo algoritmo `civil_from_days` de Howard Hinnant, todo em `i64`:
   - `z = days + 719_468`
   - `era = z.div_euclid(146_097)`
   - `doe = z - era * 146_097`
   - `yoe = (doe - doe/1460 + doe/36_524 - doe/146_096) / 365`
   - `y = yoe + era*400`
   - `doy = doe - (365*yoe + yoe/4 - yoe/100)`
   - `mp = (5*doy + 2)/153`
   - `day = doy - (153*mp + 2)/5 + 1`
   - `month = if mp < 10 { mp + 3 } else { mp - 9 }`
   - `if month <= 2 { y += 1 }`
4. `year`: `y < 0` → `0`; `y > 65_535` → `u16::MAX`; senão `y as u16`. Use `u16::try_from` com
   `unwrap_or`. `hour = secs / 3600`, `minute = secs % 3600 / 60` e `second = secs % 60`. Converta
   para `u8` com `try_from(...).unwrap_or(0)` ou com `as`, porque os valores já cabem.
5. Exemplos:
   - `(0, 0)` → `1970-01-01 00:00:00`;
   - `(1_700_000_000, -10_800)` → `2023-11-14 19:13:20`;
   - `(1_735_689_599, 3_600)` → `2025-01-01 00:59:59`.

### `parse_utc_offset` (lê a saída de `date +%z`)

1. `let raw = raw.trim();`. Se `!raw.is_ascii()`, devolva `None`. Isso é **obrigatório antes de
   fatiar a string**: `"+0é0"` não pode causar pânico.
2. Formatos aceitos, com o texto inteiro:
   - 5 bytes `[+-]HHMM`;
   - 6 bytes `[+-]HH:MM`, com `':'` no índice 3.

   Qualquer outro tamanho ou forma → `None`.
3. O primeiro byte precisa ser `+` ou `-`. `HH` e `MM` são só dígitos ASCII.
4. `HH <= 14` e `MM <= 59`; fora disso, `None`.
5. Resultado: `sinal * (HH*3600 + MM*60)`. Exemplos:
   - `"-0300\n"` → `Some(-10_800)`;
   - `"+05:30"` → `Some(19_800)`;
   - `"+1400"` → `Some(50_400)`;
   - `"+1500"`, `"Z"`, `"0300"`, `"+3:00"`, `"−0300"` (sinal de menos Unicode) → `None`.

### `default_save_dir`

- `pictures_dir` `Some(p)` → `Some(p.join("Screenshots"))`;
- senão, `home_dir` `Some(h)` → `Some(h.to_path_buf())`;
- senão, `None`.

### `suggest_save`

1. `dir` = `config.save_dir.clone()` se for `Some` e não vazio (`!as_os_str().is_empty()`); senão
   `platform_dir.map(Path::to_path_buf)`.
2. `name` = `file_name_with_extension(&config.file_name_pattern, stamp, config.image_format)`.
   - Em erro (token desconhecido ou nome vazio), use
     `file_name_with_extension(DEFAULT_FILE_NAME_PATTERN, stamp, config.image_format)`.
   - Se isso também falhar (não deveria), use `format!("Snip.{}", config.image_format.extension())`.
3. Com `dir` = `Some(d)`: `file_name` = nome do arquivo de `unique_path(d, &name, exists)`, convertido
   com `to_string_lossy().into_owned()`; se não houver nome, fica `name`. Com `dir` = `None`:
   `file_name = name`, e `exists` não é usado.
4. Exemplo: padrão `"Captura {date}"`, JPEG, `save_dir` `/data/caps` →
   `SaveSuggestion { dir: Some("/data/caps"), file_name: "Captura 2026-03-07.jpg" }`.

### `export_for_chosen_path` (caminho devolvido pelo diálogo "Salvar")

1. `ext` = extensão de `chosen` em minúsculas (`to_ascii_lowercase`), se for UTF-8.
2. `"png"` → `(chosen.to_path_buf(), ExportFormat::Png)`.
3. `"jpg"` ou `"jpeg"` → `(chosen.to_path_buf(), ExportFormat::Jpeg { quality: config.jpeg_quality.clamp(1, 100) })`.
   Nos casos 2 e 3, `exists` **não** é consultado: o diálogo já confirmou a substituição.
4. Qualquer outro caso (sem extensão ou com outra extensão):
   - `appended` = `chosen` com `"."` + `config.image_format.extension()` **acrescentado ao final
     do texto**. Use `OsString::push`, não `set_extension`: `shot.v2` → `shot.v2.png`,
     `shot.webp` → `shot.webp.png`, `shot` → `shot.jpg` (se a preferência for JPEG);
   - se `exists(&appended)`, troque por
     `unique_path(parent, nome_de_appended, &exists)`, onde `parent` =
     `appended.parent()`, ou `Path::new("")` se não houver;
   - formato = `config.export_format()`.

### Regras do modo privado

- `history_write_allowed(requested, private)` = `requested && !private`.
- `recents_visible(private)` = `!private`.

Documente no `///` que o modo privado não bloqueia salvar explicitamente nem copiar.

## Verificação

Rode `scripts/quality-gate.sh --task core` ou, com saída zero:
- `cargo fmt --check`
- `cargo test --workspace`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo doc --workspace --no-deps`

Se um teste antigo quebrar, pare e escale.
