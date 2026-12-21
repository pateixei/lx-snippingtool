# Tarefa 2B.9 — abrir arquivo, escolher pasta e colar imagem (`lx-snippingtool::image_sources`)

> **Delegação:** depende de portal e da área de transferência reais (AGENTS.md §5). Recomendado:
> o agente principal implementa, ou o Qwen implementa e o revisor faz obrigatoriamente o roteiro
> manual do fim.

Pré-requisito: 2B.4 (`lx_snip_core::import`).
Tipo de tarefa: `app` (ou `unit-tests`).

Arquivos que você pode alterar:
- `crates/lx-snippingtool/src/image_sources.rs` (novo);
- em `crates/lx-snippingtool/src/main.rs`, **só** a linha `mod image_sources;`, em ordem
  alfabética, e o `//!`.

Não toque em `clipboard.rs`, `editor.rs` nem `native_ui_gtk.py`. Não adicione dependências: use
`ashpd`, `x11rb` e `wl-clipboard-rs`, que já são dependências Linux do crate, e `tokio`.

Siga o `AGENTS.md`:
- `//!` na linha 1, com `Última alteração: 2026-12-21`;
- `///` com `Input:`/`Output:` em toda função.

Proibido: `.unwrap()`/`.expect()` fora de testes, `unsafe`, `#[allow(...)]`.

**Esta tarefa não roda sozinha.** O módulo só ganha chamadores na 2B.10, e funções sem uso no
binário geram `dead_code`, que o `clippy -D warnings` reprova; `#[allow]` é proibido. Por isso a
2B.9 é a primeira parte da sessão da 2B.10: o prompt da 2B.10 manda implementar este arquivo
antes. O gate roda uma vez só, no fim da 2B.10. Para conferir só esta parte, use
`cargo test -p lx-snippingtool image_sources`; avisos de código morto deste módulo são esperados
até a 2B.10.

## API

```rust
/// Indica se "Abrir arquivo" está disponível nesta plataforma (Linux: portal).
pub fn open_file_supported() -> bool;            // Linux: true; outras: false
/// Indica se "Colar" está disponível nesta plataforma.
pub fn paste_supported() -> bool;                // Linux: true; outras: false
/// Motivo exibido quando a ação não está disponível.
pub const UNAVAILABLE: &str = "Indisponível nesta plataforma nesta versão.";

pub async fn pick_image_file() -> Result<Option<PathBuf>, String>;
pub async fn pick_folder() -> Result<Option<PathBuf>, String>;
pub async fn read_image_file(path: PathBuf) -> Result<ImportedImage, String>;
pub async fn read_clipboard_image() -> Result<ImportedImage, String>;
```

`ImportedImage` vem de `lx_snip_core::import`. As mensagens de erro são textos para o usuário, em
pt-BR.

### `pick_image_file` (Linux)

- `SelectedFiles::open_file()`, com `.title("Abrir imagem")`, `.modal(true)` e
  `.multiple(false)`.
- Filtro `FileFilter::new("Imagens PNG ou JPEG")` com `.mimetype("image/png")`,
  `.mimetype("image/jpeg")`, `.glob("*.png")`, `.glob("*.jpg")` e `.glob("*.jpeg")`.
- `.send().await`, com erro → `Err(format!("Não foi possível abrir o seletor de arquivos: {e}"))`.
- Resposta:
  - `Cancelled` → `Ok(None)`;
  - primeiro URI → `to_file_path()`; se falhar →
    `Err("O arquivo escolhido não é local.".to_string())`.
- Não filtre por extensão depois da escolha: quem decide é `decode_image`. Arquivos sem extensão
  com PNG válido continuam aceitos.
- Fora do Linux: `Err(UNAVAILABLE.to_string())`.

### `pick_folder` (Linux)

Igual ao anterior, mas com `.title("Escolher pasta de salvamento")` e `.directory(true)`, sem
filtros. Fora do Linux: `Err(UNAVAILABLE.to_string())`.

### `read_image_file`

Em `tokio::task::spawn_blocking`, e o `JoinError` vira `Err(...)`:
1. `std::fs::metadata(&path)`. Se `len() > MAX_IMPORT_BYTES as u64`, devolva
   `Err("Arquivo grande demais.".to_string())`.
2. `std::fs::read(&path)`, com erro → `Err(format!("Não foi possível ler {}: {e}", path.display()))`.
3. `decode_image(&bytes).map_err(|e| describe_import_error(&e))`.

Esta função é a mesma em todas as plataformas.

`fn describe_import_error(e: &ImportError) -> String`, privada e pura, com teste unitário:
- `Empty` → `"Não há imagem."`;
- `TooManyBytes(_)` → `"Arquivo grande demais."`;
- `TooLarge { width, height }` → `format!("Imagem grande demais ({width}×{height}).")`;
- `Decode(_)` → `"Formato não suportado ou arquivo corrompido (use PNG ou JPEG)."`.

### `read_clipboard_image`

Em `spawn_blocking`, chame `read_clipboard_png_blocking()` e passe o resultado por
`decode_image(...).map_err(|e| describe_import_error(&e))`. Fora do Linux, devolva
`Err(UNAVAILABLE.to_string())` sem `spawn_blocking`.

`read_clipboard_png_blocking() -> Result<Vec<u8>, String>` (Linux) segue a mesma estratégia de
`clipboard.rs::hold_png`:
1. Se `WAYLAND_DISPLAY` existir **e** `XDG_CURRENT_DESKTOP` não contiver `GNOME` (maiúsculas ou
   minúsculas; replique a função privada `is_gnome_session`):
   - tente
     `wl_clipboard_rs::paste::get_contents(ClipboardType::Regular, Seat::Unspecified, MimeType::Specific("image/png"))`;
   - em `Ok((pipe, _))`, leia com `pipe.take(MAX_IMPORT_BYTES as u64 + 1).read_to_end(&mut buf)`;
     se passar do limite → `Err("Imagem grande demais.")`; senão `Ok(buf)`;
   - erro `NoMimeType` ou `ClipboardEmpty` →
     `Err("A área de transferência não contém uma imagem PNG.")`;
   - outros erros: `warn!` e passe para o passo 2.
2. X11/XWayland com `x11rb` (no GNOME Wayland, o Mutter faz a ponte da seleção):
   1. `RustConnection::connect(None)`. Crie uma janela 1×1 `INPUT_OUTPUT` filha da raiz com
      `EventMask::PROPERTY_CHANGE`, como em `copy_x11_blocking`.
   2. `intern_atom` de `CLIPBOARD`, `image/png`, `INCR` e `LX_SNIP_PASTE`.
   3. `convert_selection(win, CLIPBOARD, image/png, LX_SNIP_PASTE, CURRENT_TIME)` e `flush`.
   4. Espere `Event::SelectionNotify` com `requestor == win`, usando `poll_for_event` com
      `std::thread::sleep(10 ms)` e prazo de **2 s**. Ao estourar o prazo →
      `Err("A área de transferência não respondeu.")`. Com `property == NONE` →
      `Err("A área de transferência não contém uma imagem PNG.")`.
   5. `get_property(false, win, LX_SNIP_PASTE, AtomEnum::ANY, 0, u32::MAX / 4)`.
      - Se `reply.type_ == INCR`, siga o protocolo INCR:
        - `delete_property(win, LX_SNIP_PASTE)` e `flush`;
        - em laço, espere `Event::PropertyNotify` com `atom == LX_SNIP_PASTE` e
          `state == Property::NEW_VALUE`, prazo de 2 s por pedaço;
        - leia com `get_property(true, ...)`; valor vazio encerra; senão acumule;
        - se o total passar de `MAX_IMPORT_BYTES` →
          `Err("Imagem grande demais.")`.
      - Senão: `data = reply.value`, depois `delete_property`.
   6. `destroy_window(win)` em todos os caminhos de saída, quando possível. Devolva `Ok(data)`.

   Falha de conexão com X11 vira
   `Err(format!("Área de transferência indisponível: {e}"))`.

## Testes unitários (no próprio arquivo, `#[cfg(test)] mod tests`)

- `describe_import_error`: os quatro textos exatos.
- `open_file_supported()` e `paste_supported()` são `cfg!(target_os = "linux")`.
- `read_image_file`:
  - um PNG 2×2 gravado em `std::env::temp_dir()` (gerado com
    `lx_snip_core::export::encode_rgba`) volta com as dimensões certas;
  - um arquivo com texto devolve a mensagem de `Decode`;
  - um caminho inexistente devolve um erro que começa com `"Não foi possível ler"`.

  Use `#[tokio::test]`, se `tokio` tiver `macros` + `rt-multi-thread`, o que o workspace já tem,
  ou `tokio::runtime::Runtime::new()` no teste.

## Verificação

O gate (`scripts/quality-gate.sh --task app`) roda no fim da 2B.10.

Roteiro manual (revisor), depois da 2B.10:
1. GNOME Wayland: copie uma imagem no navegador; a 2B.10 terá o botão "Colar".
2. Copie uma captura grande (4K) e cole: passa pelo INCR.
3. Copie texto e tente colar: aparece "não contém uma imagem PNG".
4. "Abrir" escolhe PNG e JPEG; cancelar não mostra erro.
5. Em KDE/wlroots, repita o item 1.
