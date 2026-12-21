# Tarefa 2D.10 — `Ctrl+O`, `Ctrl+V` e arrastar e soltar na tela inicial e no editor Iced

Pré-requisitos: 2D.3 (idioma na tela inicial) e 2D.4 (`editor_command_args`) concluídas.
Tipo de tarefa: **`app`**.

Teste de aceite (o agente principal copia e commita antes):
`docs/designs/specs/2d-tests/drop_open_acceptance.rs` →
`crates/lx-snippingtool/src/tests/drop_open_acceptance.rs`. **Você** acrescenta no fim de
`main.rs`:

```rust
#[cfg(test)]
#[path = "tests/drop_open_acceptance.rs"]
mod drop_open_acceptance;
```

Arquivos que você pode alterar:
- `crates/lx-snippingtool/src/main.rs`;
- `crates/lx-snippingtool/src/home_view.rs`.

Não toque em testes existentes, em `editor.rs`, `native_ui*.{rs,py}` (o editor GTK é a 2D.11),
`image_sources.rs`, no núcleo nem em `Cargo.toml`.

Siga o `AGENTS.md`. Proibido em linhas novas: `.unwrap()`/`.expect()` fora de testes, `unsafe`,
`#[allow(...)]`, `todo!`, `dbg!`.

## Comportamento desejado

| Janela | `Ctrl+O` | `Ctrl+V` | Soltar arquivo |
|---|---|---|---|
| Tela inicial, Ajustes fechados | igual ao botão "Abrir arquivo" | igual ao botão "Colar" | PNG/JPEG: abre no editor (como "Abrir"); outro: aviso `Msg::UnsupportedFile` na tela |
| Tela inicial, Ajustes abertos | nada | nada (o `Ctrl+V` de um campo de texto continua colando texto) | igual à linha acima |
| Editor Iced | seletor de arquivo; o escolhido abre em **outro processo** (`--editor <arquivo>`) | nada (fica para depois) | PNG/JPEG: abre em outro processo; outro: aviso na barra de status do editor |
| Editor GTK, captura, histórico etc. | nada nesta tarefa | nada | nada |

Abrir em outro processo preserva a imagem e as anotações do editor atual (mesma ideia do botão
Ajustes da 2C). O processo filho recebe `--private` quando o atual está em modo privado.

## Parte A — `home_view.rs`

1. `HomeViewMessage` ganha, por último: `/// Arquivo solto sobre a janela.` `FileDropped(PathBuf)`.
   Atualize `Armazena:`.
2. Em `update`, braço novo:

   ```rust
   HomeViewMessage::FileDropped(path) => {
       if has_supported_extension(&path) {
           Some(HomeEffect::LoadFile(path))
       } else {
           self.status = Some(tr(self.lang, Msg::UnsupportedFile).to_string());
           None
       }
   }
   ```

   com `use lx_snip_core::import::{has_supported_extension, ImportedImage};`.

## Parte B — `main.rs`

1. Variantes novas, no fim de `enum AppMessage`:

   ```rust
   /// Atalho `Ctrl+O` (abrir imagem) em uma janela Iced.
   OpenShortcut,
   /// Atalho `Ctrl+V` (colar imagem) em uma janela Iced.
   PasteShortcut,
   /// Arquivo solto sobre uma janela Iced.
   FileDropped(PathBuf),
   /// Resposta do seletor de arquivos aberto por `Ctrl+O` no editor.
   EditorFilePicked(Result<Option<PathBuf>, String>),
   ```

2. `common_subscription` passa a ser:

   ```rust
   let keys = keyboard::on_key_press(|key, mods| match key.as_ref() {
       keyboard::Key::Named(keyboard::key::Named::Escape) => Some(AppMessage::Cancel),
       keyboard::Key::Named(keyboard::key::Named::Enter) => Some(AppMessage::ConfirmKey),
       keyboard::Key::Character("o") if mods.command() => Some(AppMessage::OpenShortcut),
       keyboard::Key::Character("v") if mods.command() => Some(AppMessage::PasteShortcut),
       _ => None,
   });
   let drops = iced::event::listen_with(|event, _status, _id| match event {
       iced::Event::Window(iced::window::Event::FileDropped(path)) => {
           Some(AppMessage::FileDropped(path))
       }
       _ => None,
   });
   let closed = iced::window::close_events().map(AppMessage::WindowClosed);
   Subscription::batch([keys, drops, closed])
   ```

   (`on_key_press` só recebe teclas que nenhum widget consumiu.) Atualize a doc da função.
3. Em `update_core`, braços novos (antes de `AppMessage::Cancel`), usando `Task::done` para
   reaproveitar o caminho dos botões:

   ```rust
   AppMessage::OpenShortcut => match &self.phase {
       AppPhase::Home(screen) if screen.settings.is_none() => Task::done(AppMessage::Home(
           HomeViewMessage::Home(HomeMessage::OpenFile),
       )),
       AppPhase::Editor(_) if self.native_editor.is_none() => {
           Task::perform(image_sources::pick_image_file(), AppMessage::EditorFilePicked)
       }
       _ => Task::none(),
   },
   AppMessage::PasteShortcut => match &self.phase {
       AppPhase::Home(screen) if screen.settings.is_none() => {
           Task::done(AppMessage::Home(HomeViewMessage::Home(HomeMessage::Paste)))
       }
       _ => Task::none(),
   },
   AppMessage::FileDropped(path) => match &self.phase {
       AppPhase::Home(_) => Task::done(AppMessage::Home(HomeViewMessage::FileDropped(path))),
       AppPhase::Editor(_) => self.open_file_in_new_editor(path),
       _ => Task::none(),
   },
   AppMessage::EditorFilePicked(res) => match res {
       Ok(Some(path)) => self.open_file_in_new_editor(path),
       Ok(None) => Task::none(),
       Err(err) => {
           self.set_editor_status(err);
           Task::none()
       }
   },
   ```

   Import: `HomeMessage` em `use lx_snip_core::home::{..}`.
4. Dois métodos novos de `AppCore`, logo antes de `config_for_save`:

   ```rust
   /// Abre um arquivo PNG/JPEG em outro processo do editor, sem fechar o editor atual.
   /// Input: `&mut self` e `path` | Output: `Task::none()`; formato recusado ou falha ao criar o
   /// processo vira mensagem na barra de status do editor.
   fn open_file_in_new_editor(&mut self, path: PathBuf) -> Task<AppMessage> {
       let lang = self.config.language.resolve(system_language());
       if !has_supported_extension(&path) {
           self.set_editor_status(i18n_text(lang, Msg::UnsupportedFile).to_string());
           return Task::none();
       }
       if let Err(err) = spawn_capture(&editor_command_args(&path, self.private)) {
           warn!(error = %err, "não foi possível abrir outro editor");
           self.set_editor_status(format!("{}: {err}", path.display()));
       }
       Task::none()
   }

   /// Mostra uma mensagem na barra de status do editor aberto (Iced ou GTK).
   /// Input: `&mut self` e `message` | Output: efeito colateral; nada fora da fase de editor.
   fn set_editor_status(&mut self, message: String) {
       if let AppPhase::Editor(editor) = &mut self.phase {
           editor.status_text = Some(message);
           if let Some(handle) = &self.native_editor {
               handle.sync_scene(&editor.scene, editor.status_text.as_deref());
           }
       }
   }
   ```

   Imports: `use lx_snip_core::i18n::{system_language, text as i18n_text, Msg};`,
   `use lx_snip_core::import::has_supported_extension;` e `editor_command_args` em
   `use lx_snip_core::launch::{..}`. Se `MAX_IMPORT_BYTES`/`decode_image` já foram importados de
   `import` (2D.5), junte num `use` só.
5. `spawn_capture` passa a aceitar `OsString` sem perder os usos atuais:

   ```rust
   fn spawn_capture<S: AsRef<std::ffi::OsStr>>(args: &[S]) -> Result<(), String> {
   ```

   (corpo igual). Atualize a doc dele ("ou `editor_command_args`").
6. `//!` de `main.rs`: cite `Ctrl+O`/`Ctrl+V`/arrastar e `open_file_in_new_editor`.

## Bordas que o teste cobre

- Soltar `.png`, `.JPG`, `.jpeg` na tela inicial → `LoadFile`, sem aviso.
- Soltar `.gif`, `.pdf` ou sem extensão → nenhum efeito e aviso em inglês com `language = en`.
- `main.rs` tem os atalhos com `mods.command()`, o `FileDropped`, as quatro mensagens,
  `open_file_in_new_editor`, `editor_command_args(` e `spawn_capture` genérico.

## Verificação

1. `scripts/quality-gate.sh --task app`.
2. Roteiro manual da seção 6 de `2d-integracao-desktop.md` (o comportamento das janelas não tem
   teste automático).
