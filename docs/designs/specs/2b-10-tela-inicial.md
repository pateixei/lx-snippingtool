# Tarefa 2B.10 — tela inicial e Ajustes em Iced, `--home` e `.desktop` (`lx-snippingtool`)

> **Delegação:** interface com janela real (AGENTS.md §5). Recomendado: o agente principal
> implementa, ou o Qwen implementa e o revisor faz obrigatoriamente o roteiro manual do fim.

Pré-requisitos: 2B.1 a 2B.8 concluídas.

**Primeiro implemente `docs/designs/specs/2b-9-fontes-de-imagem.md`** (`image_sources.rs`) nesta
mesma sessão. Depois faça o que está abaixo. O gate roda uma vez, no fim.
Tipo de tarefa: `app` (ou `unit-tests`).

Arquivos que você pode alterar:
- `crates/lx-snippingtool/src/image_sources.rs` (2B.9);
- `crates/lx-snippingtool/src/home_view.rs` (novo);
- `crates/lx-snippingtool/src/main.rs`;
- `packaging/io.github.lx_snippingtool.SnippingTool.desktop`.

**Não toque em `editor.rs`, `native_ui.rs` nem `native_ui_gtk.py`.** Não adicione dependências.

Siga o `AGENTS.md`:
- `//!` na linha 1 de todo `.rs` alterado, com `Última alteração: 2026-12-21`;
- `///` com `Input:`/`Output:` em toda função;
- `///` com `Armazena:` em todo tipo.

Proibido em linhas novas: `.unwrap()`/`.expect()` fora de testes, `unsafe`, `#[allow(...)]`. Não
crie funções com mais de 7 parâmetros.

Lógica de estado já pronta no núcleo, que você **não** deve duplicar:
- `lx_snip_core::home` (`HomeState`, `HomeMessage`, `HomeIntent`, `recent_items`, `mode_label`,
  `HOME_MODES`, `MAX_RECENTS`);
- `lx_snip_core::prefs_form` (`SettingsDraft`, `SettingsEdit`, `*_CHOICES`, `*_label`,
  `describe_file_name_error`);
- `lx_snip_core::launch::capture_command_args`;
- `lx_snip_core::import::ImportedImage`.

## 1. `home_view.rs` (novo)

### Tipos

```rust
/// Tela inicial com o painel de Ajustes opcional, na mesma janela.
#[derive(Debug, Clone)]
pub struct HomeScreen {
    pub home: HomeState,
    pub settings: Option<SettingsDraft>,   // Some = painel de Ajustes aberto
    pub status: Option<String>,            // mensagem da tela inicial (erros de abrir/colar)
    pub settings_status: Option<String>,   // mensagem do painel (erro de validação/gravação, "Ajustes salvos.")
    pub preview: Result<String, String>,   // prévia do nome (já descrita) para o padrão atual
    config: AppConfig,                     // última configuração gravada/carregada
}

#[derive(Debug, Clone)]
pub enum HomeViewMessage {
    Home(HomeMessage),
    Edit(SettingsEdit),
    PickSaveDir,
    SaveDirPicked(Result<Option<PathBuf>, String>),
    SaveSettings,
    CloseSettings,
    RestoreDefaults,
    FilePicked(Result<Option<PathBuf>, String>),
    ImageLoaded(Result<ImportedImage, String>),
    SettingsSaved(Result<AppConfig, String>),
}

/// Efeito de E/S pedido ao `AppCore`.
#[derive(Debug, Clone)]
pub enum HomeEffect {
    StartCapture(Vec<String>),   // argumentos para o processo filho
    PickFile,
    PickSaveDir,
    Paste,
    LoadFile(PathBuf),
    OpenImage(ImportedImage),
    OpenHistory,
    SaveConfig(AppConfig),
    ConfigChanged(AppConfig),
}
```

### Métodos

```rust
impl HomeScreen {
    pub fn new(config: &AppConfig, private_override: Option<bool>, recents: Vec<RecentItem>) -> Self;
    pub fn update(&mut self, msg: HomeViewMessage, stamp: &Stamp) -> Option<HomeEffect>;
    pub fn view(&self) -> Element<'_, HomeViewMessage>;
}
```

`new`:
- `home = HomeState::new(config, private_override)`, seguido de `home.set_recents(recents)`;
- `settings = None`, `status = None`, `settings_status = None`, `preview = Ok(String::new())`;
- `config = config.clone()`.

`update(msg, stamp)`:
- `Home(m)`: `match self.home.update(m)`:
  - `Some(StartCapture(cmd))` → `Some(HomeEffect::StartCapture(capture_command_args(&cmd)))`;
  - `Some(PickFile)` → `Some(PickFile)`;
  - `Some(Paste)` → `Some(Paste)`;
  - `Some(OpenEditor(p))` → `Some(LoadFile(p))`;
  - `Some(OpenHistory)` → `Some(OpenHistory)`;
  - `Some(OpenSettings)` →
    `self.settings = Some(SettingsDraft::new(self.config.clone()))`,
    `self.settings_status = None`, `self.refresh_preview(stamp)`, e devolve `None`;
  - `None` → `None`.
- `Edit(e)`: se `settings` é `Some(d)`, `d.apply(e)` e `refresh_preview(stamp)`. Devolve `None`.
- `PickSaveDir` → `Some(HomeEffect::PickSaveDir)`.
- `SaveDirPicked(Ok(Some(p)))` → igual a `Edit(SettingsEdit::SaveDir(Some(p)))`.
  `Ok(None)` → nada. `Err(e)` → `settings_status = Some(e)`.
- `SaveSettings`: se `settings` é `Some(d)`, `match d.validate(stamp)`:
  - `Ok(cfg)` → `Some(SaveConfig(cfg))`;
  - `Err(e)` → `settings_status = Some(describe_file_name_error(&e))` e `None`.
- `CloseSettings` → `settings = None`, `settings_status = None`. Edições não salvas são
  descartadas.
- `RestoreDefaults`: `d.restore_defaults()`, `refresh_preview(stamp)` e
  `settings_status = Some("Padrões restaurados. Clique em Salvar para gravar.".into())`.
- `SettingsSaved(Ok(cfg))`:
  - `self.config = cfg.clone()`;
  - se `settings` é `Some(d)`, `d.mark_saved(cfg.clone())`;
  - `home.config_changed(&cfg)`;
  - `settings_status = Some("Ajustes salvos.".into())`;
  - devolve `Some(ConfigChanged(cfg))`.
- `SettingsSaved(Err(e))` → `settings_status = Some(format!("Não foi possível salvar: {e}"))`.
- `FilePicked(Ok(Some(p)))` → `Some(LoadFile(p))`. `Ok(None)` → `None`.
  `Err(e)` → `status = Some(e)`, `None`.
- `ImageLoaded(Ok(img))` → `Some(OpenImage(img))`. `Err(e)` → `status = Some(e)`, `None`.

`fn refresh_preview(&mut self, stamp: &Stamp)`, privada:
- `preview = d.file_name_preview(stamp).map_err(|e| describe_file_name_error(&e))`;
- sem rascunho, `Ok(String::new())`.

### `view`, em Iced 0.13

Use `iced::widget::{button, column, row, text, text_input, pick_list, slider, toggler, scrollable, container}`.
Para `pick_list` com `TimingPreference` etc., crie uma struct privada de opção,
`struct Choice<T> { value: T, label: &'static str }`, com `Display` = `label`, `PartialEq` pelo
`value` e `Clone`, porque o `pick_list` exige `ToString + PartialEq + Clone`.

**Tela inicial** (`settings == None`), em uma `column` com espaçamento de 12 e padding de 16:
1. Linha de ações:
   - `button("Novo")` → `Home(New)`;
   - `pick_list` do modo (`HOME_MODES`, rótulo `mode_label`) → `Home(SelectMode)`;
   - `pick_list` do atraso (`VALID_DELAY_SECS`, rótulo `delay_label`) → `Home(SelectDelay)`;
   - `button("Gravar")` → `Home(Record)`.
2. Linha:
   - `button("Abrir arquivo")` → `Home(OpenFile)`, **sem `on_press`** se
     `!image_sources::open_file_supported()`; nesse caso mostre `UNAVAILABLE` ao lado, em texto
     pequeno;
   - `button("Colar")` → `Home(Paste)`, idem com `paste_supported()`;
   - `button("Histórico")` → `Home(OpenHistory)`;
   - `button("Ajustes")` → `Home(OpenSettings)`.
3. `text("Recentes")`. Se `home.is_private()`:
   `text("Modo privado: recentes ocultos.")`. Senão, para cada `RecentItem`, um
   `button(text(format!("{} — {}", nome_do_arquivo, item.label)))` →
   `Home(OpenRecent(item.path.clone()))`. Lista vazia: `text("Nenhuma captura recente.")`.
   Miniaturas ficam para o incremento 6 (histórico).
4. Se `status` for `Some(s)`, `text(s)`.

**Painel de Ajustes** (`settings == Some(d)`), dentro de `scrollable`, com `c = d.current()`.
Cada linha tem um rótulo e um controle:
- "Momento da captura": `pick_list(TIMING_CHOICES)` → `Edit(Timing)`.
- "Escurecimento do seletor": `slider(0..=MAX_OVERLAY_OPACITY, c.overlay_opacity)` →
  `Edit(OverlayOpacity)`, com `text(format!("{}%", c.overlay_opacity))`.
- "Depois da captura": `pick_list(AFTER_CHOICES)` → `Edit(AfterCapture)`.
- "Pasta de salvamento":
  - `text(c.save_dir` exibido com `display()`, ou `"Padrão (Imagens/Screenshots)")`;
  - `button("Escolher…")` → `PickSaveDir`, desativado se `!open_file_supported()`;
  - `button("Usar padrão")` → `Edit(SaveDir(None))`.
- "Nome do arquivo": `text_input("Snip_{date}_{time}", &c.file_name_pattern)` com
  `.on_input(|s| Edit(FileNamePattern(s)))`. Embaixo, `preview`: `Ok(n)` → `text(format!("Exemplo: {n}"))`;
  `Err(m)` → `text(m)`.
- "Formato": `pick_list(FORMAT_CHOICES)` → `Edit(ImageFormat)`. Se for `Jpeg`, também
  `slider(1..=100, c.jpeg_quality)` → `Edit(JpegQuality)` com `text(format!("Qualidade {}", q))`.
- "Tema": `pick_list(THEME_CHOICES)` → `Edit(Theme)`.
- "Modo privado": `toggler(c.private_mode)` → `Edit(PrivateMode)`, com o texto
  "Não grava capturas no histórico e oculta recentes. Salvar e copiar continuam disponíveis."
- "Notificações": `toggler(c.notify)` → `Edit(Notify)`.
- Rodapé:
  - `button("Salvar")` → `SaveSettings`, com `on_press` só se `d.is_dirty()`;
  - `button("Restaurar padrões")` → `RestoreDefaults`;
  - `button("Voltar")` → `CloseSettings`;
  - `settings_status`, se houver.

No Iced 0.13, `slider` trabalha com tipos numéricos: use `u8` direto, se compilar, ou `f32` com
conversão `as u8` depois de `round()`. `toggler` no 0.13 é `toggler(is_checked).on_toggle(f)`.
Confira a assinatura em `~/.cargo/registry/src/*/iced_widget-0.13.4/src/` antes de usar.

## 2. `main.rs`

1. `mod home_view;` em ordem alfabética, mais os imports necessários.
2. `WindowInfo::Home`, `AppPhase::Home(Box<HomeScreen>)` e `AppMessage::Home(HomeViewMessage)`.
   Atualize os `///` (`Armazena:`). Acrescente `AppPhase::Home(_)` em **todos** os `match`
   exaustivos; o compilador aponta onde. Em geral ele entra junto de `AppPhase::History(_)` nos
   braços que devolvem `Task::none()`.
3. Função nova em `impl AppCore`:

   ```rust
   /// Abre a janela Iced da tela inicial com a fase já em `AppPhase::Home`.
   /// Input: `&mut self` | Output: tarefa que abre a janela.
   fn open_home_window(&mut self) -> Task<AppMessage>
   ```

   Ela chama `close_native_editor()`, `close_native_history()` e `close_all_windows_task()`
   (guarde o resultado como `close_old`), depois
   `iced::window::open(Settings { size: Size::new(720.0, 560.0), decorations: true, ..Default::default() })`
   e `self.windows.insert(id, WindowInfo::Home)`. Devolve `Task::batch([close_old, open_task.discard()])`.
   A fase **não** é alterada aqui: quem chama já a pôs em `Home`.
4. `initial_iced_task`: antes do teste de `History`, inclua
   `if matches!(self.phase, AppPhase::Home(_)) { return self.open_home_window(); }`.
5. `view_core`: `AppPhase::Home(screen) => screen.view().map(AppMessage::Home)`.
6. `update_core`, braço `AppMessage::Home(msg)`:

   ```rust
   let AppPhase::Home(screen) = &mut self.phase else { return Task::none(); };
   let stamp = local_clock::now_stamp();
   match screen.update(msg, &stamp) { ... }
   ```

   Cada efeito vira:
   - `StartCapture(args)`:
     1. `self.phase = AppPhase::Exiting;`. **Obrigatório antes de fechar a janela**: sem isso,
        `WindowClosed` encerra o app antes de disparar o filho.
     2. `let close = self.close_all_windows_task();`
     3. `let spawn = Task::perform(async move { tokio::time::sleep(Duration::from_millis(250)).await; spawn_capture(&args) }, |res| match res { Ok(()) => AppMessage::FinishExit, Err(e) => AppMessage::HomeSpawnFailed(e) });`
     4. `Task::batch([close, spawn])`.
   - `PickFile` → `Task::perform(image_sources::pick_image_file(), |r| AppMessage::Home(HomeViewMessage::FilePicked(r)))`.
   - `PickSaveDir` → idem, com `pick_folder()` e `SaveDirPicked`.
   - `Paste` → `Task::perform(image_sources::read_clipboard_image(), |r| AppMessage::Home(HomeViewMessage::ImageLoaded(r)))`.
   - `LoadFile(p)` → idem, com `read_image_file(p)`.
   - `OpenImage(img)` →
     `self.open_editor_window(EditorState::new(img.rgba, img.width, img.height).with_theme(UiTheme::from_dark(self.system_dark)))`.
   - `OpenHistory` → `self.open_history_window()`.
   - `SaveConfig(cfg)`:

     ```rust
     Task::perform(
         async move {
             tokio::task::spawn_blocking(move || {
                 lx_snip_core::config::save_atomic(&cfg).map(|()| cfg).map_err(|e| e.to_string())
             })
             .await
             .map_err(|e| e.to_string())
             .and_then(|r| r)
         },
         |r| AppMessage::Home(HomeViewMessage::SettingsSaved(r)),
     )
     ```

   - `ConfigChanged(cfg)`:
     - `self.system_dark = cfg.theme.resolve_dark(native_ui::detect_system_dark_theme());`
     - `self.config = cfg;`
     - `Task::none()`.
   - `None` → `Task::none()`.
7. Nova variante `AppMessage::HomeSpawnFailed(String)` →
   `self.open_error_window(format!("Não foi possível iniciar a captura: {e}"))`.
8. Função livre nova:

   ```rust
   /// Inicia uma captura em outro processo deste mesmo executável.
   /// Input: argumentos (`capture_command_args`) | Output: `Ok(())` se o processo foi criado.
   fn spawn_capture(args: &[String]) -> Result<(), String>
   ```

   `std::env::current_exe()` → `Command::new(exe).args(args).stdin(Stdio::null()).spawn()`. Os
   erros viram `to_string()`. O `Child` é descartado: o filho continua depois que este processo
   sai.
9. Em `main()`:
   - substitua o `exit(2)` provisório da 2B.7 para `LaunchIntent::Home`. O `initial_phase` passa
     a ser:

     ```rust
     LaunchIntent::Home => {
         let entries = store.list().unwrap_or_default();
         let recents = recent_items(&entries, std::time::SystemTime::now(), MAX_RECENTS);
         AppPhase::Home(Box::new(HomeScreen::new(&config, launch_plan.private_override, recents)))
     }
     ```

   - `store.list()` devolve `Result`; `unwrap_or_default` é permitido;
   - como `is_capture_invocation` é `false`, não há trava, ao vivo nem layer-shell: o runner é
     `iced::daemon`, o mesmo do histórico. Confira que `AppCore` recebe `core.private = private`.
10. `WindowClosed`: não precisa de código novo. Com a fase em `Home`, fechar a última janela
    encerra o app pela regra atual (`windows.is_empty()`). Confirme isso.

## 3. `.desktop`

Em `packaging/io.github.lx_snippingtool.SnippingTool.desktop`:
- troque **só** o `Exec` principal de `lx-snippingtool --mode rect` para `lx-snippingtool --home`;
- as seções `[Desktop Action NewSnip]` (`--mode rect`) e `[Desktop Action History]`
  (`--history`) e a linha `Actions=NewSnip;History;` ficam idênticas.

O atalho do GNOME (`install_gnome_shortcut`) não muda.

## Verificação

`scripts/quality-gate.sh --task app` com saída zero.

Roteiro manual (revisor, GNOME Wayland e uma sessão X11):
1. `cargo run -- --home` abre a janela.
   - "Novo" com o modo Janela e 3 s: a tela inicial some, a captura ocorre e ela **não** aparece
     no fundo congelado.
   - "Gravar" inicia `--mode record`.
2. "Abrir arquivo" com PNG e com JPEG abre o editor. Com GIF, a mensagem aparece na tela inicial.
3. "Colar" depois de copiar uma imagem abre o editor; depois de copiar texto, aparece a mensagem.
4. Recentes:
   - listam até 8 capturas do histórico; clicar abre o editor;
   - com `--home --private` ou com o modo privado ligado nos Ajustes, ficam ocultos.
5. Ajustes:
   - o padrão `{foo}` mostra a mensagem e Salvar não grava;
   - Salvar grava `config.toml` (confira o arquivo);
   - "Restaurar padrões" seguido de Salvar volta ao padrão;
   - trocar o tema para Escuro muda a janela.
6. O menu de apps abre a tela inicial. "Nova captura" e "Histórico" (clique direito) continuam
   iguais. `Ctrl+Shift+S` continua capturando ao vivo direto.
7. Uma captura com o modo privado ligado não cria arquivo em `~/.local/share/lx-snippingtool/snips/`,
   nem ao copiar do editor.
