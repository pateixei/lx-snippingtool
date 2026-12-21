# Tarefa 2B.8 — salvar com preferências, relógio local, opacidade e tema (`lx-snippingtool`)

Pré-requisitos: 2B.1, 2B.3 e 2B.7 concluídas.
Tipo de tarefa: `app`, ou `unit-tests` se o gate ainda não tiver `app`.

Arquivos que você pode alterar:
- `crates/lx-snippingtool/src/local_clock.rs` (novo);
- `crates/lx-snippingtool/src/save_dialog.rs` (novo);
- `crates/lx-snippingtool/src/main.rs`;
- `crates/lx-snippingtool/src/overlay.rs`.

**Não toque em `editor.rs` nem em `native_ui_gtk.py`**: há edições não commitadas do usuário
nesses arquivos em outro checkout. Não adicione dependências: nada de `chrono`, `time` nem `jiff`.

Siga o `AGENTS.md`:
- `//!` na linha 1 de todo `.rs` alterado, com `Última alteração: 2026-12-21`;
- `///` com `Input:`/`Output:` em toda função;
- `///` com `Armazena:` em todo tipo.

Proibido em linhas novas: `.unwrap()`/`.expect()` fora de testes, `unsafe`, `#[allow(...)]`.
Mantenha os `cfg` simétricos: o crate também compila no Windows.

## 1. `local_clock.rs` (novo)

```rust
/// Data e hora locais de agora, para nomes de arquivo.
/// Input: nenhum | Output: `Stamp` local (UTC se o fuso não puder ser lido).
pub fn now_stamp() -> lx_snip_core::settings::Stamp
```

Passos:
1. `unix_now_secs() -> i64`, privada:
   - `SystemTime::now().duration_since(UNIX_EPOCH)`. `Ok(d)` →
     `i64::try_from(d.as_secs()).unwrap_or(i64::MAX)`;
   - `Err(e)` → `-i64::try_from(e.duration().as_secs()).unwrap_or(i64::MAX)`.
2. `local_utc_offset_secs() -> i32`, privada:
   - `#[cfg(unix)]`: roda `std::process::Command::new("date").arg("+%z").output()`. Com status de
     sucesso, converte `stdout` com `String::from_utf8_lossy` e chama
     `lx_snip_core::save_plan::parse_utc_offset`. Qualquer falha →
     `tracing::warn!("fuso local indisponível; usando UTC")` e `0`;
   - `#[cfg(not(unix))]`: `0`, com `///` explicando que no Windows o nome sai em UTC nesta etapa.
3. `now_stamp()` = `stamp_from_unix(unix_now_secs(), local_utc_offset_secs())`.

Registre `mod local_clock;` em `main.rs`, em ordem alfabética.

## 2. `save_dialog.rs` (novo)

```rust
/// Abre "Salvar" já com pasta, nome e formato das preferências e grava a imagem anotada.
/// Input: pixels base, dimensões, cena e `AppConfig` | Output: caminho salvo, `None` se cancelado.
pub async fn save_with_preferences(
    base_rgba: Vec<u8>,
    width: u32,
    height: u32,
    scene: lx_snip_core::scene::AnnotationScene,
    config: lx_snip_core::config::AppConfig,
) -> Result<Option<std::path::PathBuf>, String>
```

E a função privada `platform_save_dir() -> Option<PathBuf>`, que usa
`directories::UserDirs::new()` e chama
`lx_snip_core::save_plan::default_save_dir(dirs.picture_dir(), Some(dirs.home_dir()))`. Sem
`UserDirs`, devolve `None`.

### Linux (`#[cfg(target_os = "linux")]`)

1. Monte a sugestão:
   - `let stamp = crate::local_clock::now_stamp();`
   - `let platform = platform_save_dir();`
   - `let suggestion = suggest_save(&config, platform.as_deref(), &stamp, |p| p.exists());`
2. `folder`: se `suggestion.dir` é `Some(d)`, tente `std::fs::create_dir_all(&d)`. Em erro,
   `warn!` e `None`; senão `Some(d)`.
3. Função privada `fn request(file_name: &str, format: ImageFormat) -> SaveFileRequest`, que
   monta, com `ashpd::desktop::file_chooser::{FileFilter, SelectedFiles, SaveFileRequest}`:
   - `SelectedFiles::save_file().title("Salvar captura").modal(true).current_name(file_name)`;
   - filtro PNG: `FileFilter::new("Imagem PNG").glob("*.png")`;
   - filtro JPEG: `FileFilter::new("Imagem JPEG").glob("*.jpg").glob("*.jpeg")`;
   - `.filter(...)` com os dois, **o da preferência primeiro**, e `.current_filter(<o da preferência>)`.
     `FileFilter` é `Clone`.
4. `let builder = request(&suggestion.file_name, config.image_format);`. Se `folder` for
   `Some(d)`, faça `match builder.current_folder(&d)`: `Ok(b)` → `b`; `Err(e)` → `warn!` e um novo
   `request(...)` sem pasta. `current_folder` consome o builder e devolve `Result`.
5. `let sent = builder.send().await;`. Em `Err(e)`, o portal está indisponível ou recusou as
   opções:
   - `warn!(error = %e, ...)`;
   - **fallback**: `return crate::editor::save_as_via_portal(base_rgba, width, height, scene).await;`.

   O fallback mantém o diálogo antigo vivo e também evita que a função de `editor.rs` vire código
   morto no Linux.
6. Resposta, igual à função atual em `editor.rs`:
   - `ashpd::Error::Response(ashpd::desktop::ResponseError::Cancelled)` → `Ok(None)`;
   - outro erro → `Err(e.to_string())`;
   - sem URI → `Ok(None)`;
   - `uri.to_file_path()` falhando → `Err(format!("portal returned non-file URI: {uri}"))`.
7. `let (path, format) = export_for_chosen_path(&chosen, &config, |p| p.exists());`
8. `render_and_export(&base_rgba, width, height, &scene, format)`, com erro → `to_string()`, e
   `std::fs::write(&path, encoded)`, com erro → `to_string()`. Devolva `Ok(Some(path))`.

### Outras plataformas (`#[cfg(not(target_os = "linux"))]`)

Delegue sem mudança: `crate::editor::save_as_via_portal(base_rgba, width, height, scene).await`.
O parâmetro `config` se chama `_config` nesse `cfg`. Documente que o diálogo do Windows não usa as
preferências nesta etapa.

Registre `mod save_dialog;` em `main.rs`.

## 3. `main.rs`

1. Nos dois pontos que hoje chamam `save_as_via_portal(base_rgba, width, height, scene)`, o ramo
   `EditorAction::RunSaveAs` do Iced e `NativeEditorEvent::Save` do GTK:
   - capture `let config = self.config.clone();` antes do `async move`;
   - chame `save_dialog::save_with_preferences(base_rgba, width, height, scene, config).await`;
   - o restante (abrir a pasta salva e `SaveCompleted`) não muda.

   Remova `save_as_via_portal` do `use crate::editor::{...}` se ficar sem uso.
2. Tema: em `main()`, troque
   `let system_dark = native_ui::detect_system_dark_theme();` por
   `let system_dark = config.theme.resolve_dark(native_ui::detect_system_dark_theme());`.
3. Opacidade: onde o overlay é criado (`OverlayState::new(...).with_dark_theme(self.system_dark)`),
   acrescente `.with_dim_alpha(self.config.overlay_alpha())`.

## 4. `overlay.rs`

1. `OverlayState` ganha o campo `dim_alpha: f32`.
   - Atualize o `///` (`Armazena:`, e `with_dim_alpha` em "Principais métodos").
   - Constante privada: `/// Alfa padrão do escurecimento (o valor fixo anterior).`
     `const DEFAULT_DIM_ALPHA: f32 = 0.38;`.
   - `new` inicializa `dim_alpha: DEFAULT_DIM_ALPHA`.
2. Builder:

   ```rust
   /// Define a opacidade do escurecimento do fundo congelado.
   /// Input: `mut self`, `alpha` (`0.0..=1.0`; fora disso é limitado) | Output: `Self` atualizado.
   pub fn with_dim_alpha(mut self, alpha: f32) -> Self
   ```

   Corpo: `self.dim_alpha = if alpha.is_finite() { alpha.clamp(0.0, 1.0) } else { DEFAULT_DIM_ALPHA }; self`.
3. Em `draw` do `OverlayCanvas`, troque `Color::from_rgba(0.0, 0.0, 0.0, 0.38)` por
   `Color::from_rgba(0.0, 0.0, 0.0, self.state.dim_alpha)`.
4. No `#[cfg(test)] mod tests` existente de `overlay.rs`, acrescente um teste:
   - `OverlayState::new(...)` tem `dim_alpha == 0.38`;
   - `with_dim_alpha(0.5)` → `0.5`;
   - `with_dim_alpha(2.0)` → `1.0`;
   - `with_dim_alpha(f32::NAN)` → `0.38`.

   Use o mesmo `CapturedImage` 2×2 dos testes vizinhos.

## Verificação

`scripts/quality-gate.sh --task app` (ou `unit-tests`) com saída zero.

Roteiro manual, só com desktop GNOME Wayland, a cargo do revisor:
1. Em `~/.config/lx-snippingtool/config.toml`, use `file_name_pattern = "Teste {time}"`,
   `image_format = "jpeg"`, `jpeg_quality = 50` e `overlay_opacity = 70`.
2. `cargo run -- --mode rect`: o fundo fica mais escuro. Selecione e, no editor, clique em
   "Salvar":
   - o diálogo abre em `~/Imagens/Screenshots` (ou na pasta `save_dir`), com nome
     `Teste HH-MM-SS.jpg` e filtro JPEG;
   - salvando sem extensão, o arquivo ganha `.jpg`.
3. Com `theme = "dark"` e o sistema claro, o editor abre escuro.
