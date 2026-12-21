//! Módulo: `home_view`
//! Objetivos: Montar a tela inicial do `lx-snippingtool` e o painel de Ajustes na mesma janela Iced,
//! transformando cliques em mensagens, traduzindo as intenções do núcleo (`HomeState`) em efeitos de
//! E/S para o `AppCore`, exibindo o rascunho de preferências com prévia do nome de arquivo e usando
//! textos pelo catálogo `lx_snip_core::i18n`, com seletor de idioma e dicas.
//! Principais itens: `HomeScreen` (incluindo `HomeScreen::with_settings_open`), `HomeViewMessage`,
//! `HomeEffect`, a opção privada `Choice` e o tratamento de arquivos soltos na janela.
//! Última alteração: 2026-12-21

use std::path::PathBuf;

use iced::widget::{
    button, container, pick_list, row, scrollable, slider, text, text_input, toggler, tooltip,
    Button, Column, Row,
};
use iced::{Alignment, Element, Length};
use lx_snip_core::config::{
    AppConfig, CaptureMode, ImageFormat, ThemePreference, TimingPreference, MAX_OVERLAY_OPACITY,
    VALID_DELAY_SECS,
};
use lx_snip_core::delivery::AfterCapture;
use lx_snip_core::home::{HomeIntent, HomeMessage, HomeState, RecentItem, HOME_MODES, MAX_RECENTS};
use lx_snip_core::i18n::{
    after_text, delay_text, file_name_error_text, language_text, mode_text, system_language,
    text as tr, text_with, theme_text, timing_text, Language, LanguagePreference, Msg,
    LANGUAGE_CHOICES,
};
use lx_snip_core::import::{has_supported_extension, ImportedImage};
use lx_snip_core::launch::capture_command_args;
use lx_snip_core::prefs_form::{
    format_label, SettingsDraft, SettingsEdit, AFTER_CHOICES, FORMAT_CHOICES, THEME_CHOICES,
    TIMING_CHOICES,
};
use lx_snip_core::settings::Stamp;

use crate::image_sources;

/// Mensagens da tela inicial e do painel de Ajustes tratadas por `HomeScreen::update`.
/// Armazena: variantes `Home`, `Edit`, `PickSaveDir`, `SaveDirPicked`, `SaveSettings`,
/// `CloseSettings`, `RestoreDefaults`, `FilePicked`, `ImageLoaded`, `SettingsSaved` e `FileDropped` |
/// Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone)]
pub enum HomeViewMessage {
    /// Mensagem da tela inicial tratada por `HomeState`.
    Home(HomeMessage),
    /// Edição de um campo do painel de Ajustes.
    Edit(SettingsEdit),
    /// Pedido para escolher a pasta de salvamento.
    PickSaveDir,
    /// Resposta do seletor de pastas.
    SaveDirPicked(Result<Option<PathBuf>, String>),
    /// Pedido para gravar as preferências do painel.
    SaveSettings,
    /// Botão "Voltar": fecha o painel e descarta edições não salvas.
    CloseSettings,
    /// Botão "Restaurar padrões".
    RestoreDefaults,
    /// Resposta do seletor de arquivos.
    FilePicked(Result<Option<PathBuf>, String>),
    /// Imagem lida da área de transferência.
    ImageLoaded(Result<ImportedImage, String>),
    /// Resultado da gravação das preferências.
    SettingsSaved(Result<AppConfig, String>),
    /// Arquivo solto sobre a janela.
    FileDropped(PathBuf),
}

/// Efeito de E/S pedido ao `AppCore` pela tela inicial.
/// Armazena: variantes `StartCapture`, `PickFile`, `PickSaveDir`, `Paste`, `LoadFile`, `OpenImage`,
/// `OpenHistory`, `SaveConfig` e `ConfigChanged` | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone)]
pub enum HomeEffect {
    /// Dispara uma captura em outro processo com os argumentos indicados.
    StartCapture(Vec<String>),
    /// Abre o seletor de imagens.
    PickFile,
    /// Abre o seletor de pastas de salvamento.
    PickSaveDir,
    /// Lê a imagem da área de transferência.
    Paste,
    /// Carrega o arquivo no editor de anotações.
    LoadFile(PathBuf),
    /// Abre o editor com a imagem importada.
    OpenImage(ImportedImage),
    /// Abre a janela do histórico local.
    OpenHistory,
    /// Grava as preferências em `config.toml`.
    SaveConfig(AppConfig),
    /// Preferências gravadas; o `AppCore` atualiza tema e configuração.
    ConfigChanged(AppConfig),
}

/// Tela inicial com o painel de Ajustes opcional, na mesma janela.
/// Armazena: `home`, `settings` (algum = painel aberto), `status`, `settings_status`, `preview`,
/// `config` e `lang` | Principais métodos: `new`, `with_settings_open`, `language`, `update` e `view`.
#[derive(Debug, Clone)]
pub struct HomeScreen {
    /// Estado puro da tela inicial (modo, atraso, privacidade e recentes).
    pub home: HomeState,
    /// Rascunho do painel de Ajustes; `None` fecha o painel.
    pub settings: Option<SettingsDraft>,
    /// Mensagem da tela inicial, como erros de abrir arquivo ou colar.
    pub status: Option<String>,
    /// Mensagem do painel de Ajustes, como validação e gravação.
    pub settings_status: Option<String>,
    /// Prévia já descrita do nome de arquivo para o padrão atual.
    pub preview: Result<String, String>,
    /// Última configuração gravada ou carregada.
    config: AppConfig,
    /// Idioma efetivo dos textos da janela.
    lang: Language,
}

impl HomeScreen {
    /// Prepara a tela inicial a partir das preferências, do override da linha de comando e do
    /// histórico já lido.
    /// Input: `config`, `private_override` e `recents` | Output: `HomeScreen` com o painel fechado
    /// e sem mensagens.
    pub fn new(
        config: &AppConfig,
        private_override: Option<bool>,
        recents: Vec<RecentItem>,
    ) -> Self {
        let mut home = HomeState::new(config, private_override);
        home.set_recents(recents);
        Self {
            home,
            settings: None,
            status: None,
            settings_status: None,
            preview: Ok(String::new()),
            config: config.clone(),
            lang: config.language.resolve(system_language()),
        }
    }

    /// Abre o painel de Ajustes logo na criação, como se o botão "Ajustes" tivesse sido acionado.
    /// Input: `self` recém-criado e `stamp` com a data e hora locais | Output: `HomeScreen` com o
    /// rascunho das preferências atuais, sem mensagens e com a prévia do nome de arquivo.
    pub fn with_settings_open(mut self, stamp: &Stamp) -> Self {
        let _ = self.update_home(HomeMessage::OpenSettings, stamp);
        self
    }

    /// Devolve o idioma efetivo dos textos da janela.
    /// Input: `&self` | Output: `Language` resolvida de `AppConfig::language` e do sistema.
    pub fn language(&self) -> Language {
        self.lang
    }

    /// Processa uma mensagem da interface e devolve o efeito de E/S pedido, se houver.
    /// Input: `msg` e `stamp` com a data e hora locais | Output: `Some(HomeEffect)` para as ações
    /// com E/S e `None` para escolhas e mensagens já resolvidas no estado.
    pub fn update(&mut self, msg: HomeViewMessage, stamp: &Stamp) -> Option<HomeEffect> {
        match msg {
            HomeViewMessage::Home(inner) => self.update_home(inner, stamp),
            HomeViewMessage::Edit(edit) => {
                self.apply_edit(edit, stamp);
                None
            }
            HomeViewMessage::PickSaveDir => Some(HomeEffect::PickSaveDir),
            HomeViewMessage::SaveDirPicked(res) => self.update_save_dir_picked(res, stamp),
            HomeViewMessage::SaveSettings => self.update_save_settings(stamp),
            HomeViewMessage::CloseSettings => {
                self.settings = None;
                self.settings_status = None;
                None
            }
            HomeViewMessage::RestoreDefaults => self.update_restore_defaults(stamp),
            HomeViewMessage::FilePicked(res) => match res {
                Ok(Some(path)) => Some(HomeEffect::LoadFile(path)),
                Ok(None) => None,
                Err(err) => {
                    self.status = Some(err);
                    None
                }
            },
            HomeViewMessage::ImageLoaded(res) => match res {
                Ok(image) => Some(HomeEffect::OpenImage(image)),
                Err(err) => {
                    self.status = Some(err);
                    None
                }
            },
            HomeViewMessage::SettingsSaved(res) => self.update_settings_saved(res),
            HomeViewMessage::FileDropped(path) => {
                if has_supported_extension(&path) {
                    Some(HomeEffect::LoadFile(path))
                } else {
                    self.status = Some(tr(self.lang, Msg::UnsupportedFile).to_string());
                    None
                }
            }
        }
    }

    /// Renderiza a tela inicial ou o painel de Ajustes, conforme o rascunho aberto.
    /// Input: `&self` | Output: `Element<'_, HomeViewMessage>`.
    pub fn view(&self) -> Element<'_, HomeViewMessage> {
        let body: Column<'_, HomeViewMessage> = match &self.settings {
            Some(draft) => self.settings_panel(draft),
            None => self.home_panel(),
        };
        container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    /// Traduz a mensagem da tela inicial na intenção do núcleo e no efeito pedido.
    /// Input: `msg` da tela inicial e `stamp` | Output: `Some(HomeEffect)` ou `None`.
    fn update_home(&mut self, msg: HomeMessage, stamp: &Stamp) -> Option<HomeEffect> {
        match self.home.update(msg)? {
            HomeIntent::StartCapture(cmd) => {
                Some(HomeEffect::StartCapture(capture_command_args(&cmd)))
            }
            HomeIntent::PickFile => Some(HomeEffect::PickFile),
            HomeIntent::Paste => Some(HomeEffect::Paste),
            HomeIntent::OpenEditor(path) => Some(HomeEffect::LoadFile(path)),
            HomeIntent::OpenHistory => Some(HomeEffect::OpenHistory),
            HomeIntent::OpenSettings => {
                self.settings = Some(SettingsDraft::new(self.config.clone()));
                self.settings_status = None;
                self.refresh_preview(stamp);
                None
            }
        }
    }

    /// Aplica a edição de um campo do painel e atualiza a prévia do nome de arquivo.
    /// Input: `edit` e `stamp` | Output: efeito colateral no rascunho e na prévia.
    fn apply_edit(&mut self, edit: SettingsEdit, stamp: &Stamp) {
        if let Some(draft) = &mut self.settings {
            draft.apply(edit);
        }
        self.refresh_preview(stamp);
    }

    /// Adota a pasta escolhida no seletor, guardando o erro quando a escolha falhar.
    /// Input: `res` do seletor de pastas e `stamp` | Output: `None` sempre.
    fn update_save_dir_picked(
        &mut self,
        res: Result<Option<PathBuf>, String>,
        stamp: &Stamp,
    ) -> Option<HomeEffect> {
        match res {
            Ok(Some(path)) => {
                self.apply_edit(SettingsEdit::SaveDir(Some(path)), stamp);
                None
            }
            Ok(None) => None,
            Err(err) => {
                self.settings_status = Some(err);
                None
            }
        }
    }

    /// Valida o rascunho e pede a gravação quando ele pode ser gravado.
    /// Input: `stamp` | Output: `Some(HomeEffect::SaveConfig)` ou `None` com a mensagem de erro.
    fn update_save_settings(&mut self, stamp: &Stamp) -> Option<HomeEffect> {
        let draft = self.settings.as_ref()?;
        match draft.validate(stamp) {
            Ok(config) => Some(HomeEffect::SaveConfig(config)),
            Err(err) => {
                self.settings_status = Some(file_name_error_text(self.lang, &err));
                None
            }
        }
    }

    /// Devolve os campos do painel aos padrões, avisando que ainda falta salvar.
    /// Input: `stamp` | Output: `None` com a mensagem do rodapé do painel.
    fn update_restore_defaults(&mut self, stamp: &Stamp) -> Option<HomeEffect> {
        if let Some(draft) = &mut self.settings {
            draft.restore_defaults();
        }
        self.refresh_preview(stamp);
        self.settings_status = Some(tr(self.lang, Msg::DefaultsRestored).into());
        None
    }

    /// Adota a configuração gravada e avisa o `AppCore` sobre a mudança de tema e privacidade.
    /// Input: `res` da gravação | Output: `Some(HomeEffect::ConfigChanged)` no sucesso.
    fn update_settings_saved(&mut self, res: Result<AppConfig, String>) -> Option<HomeEffect> {
        match res {
            Ok(config) => {
                self.config = config.clone();
                if let Some(draft) = &mut self.settings {
                    draft.mark_saved(config.clone());
                }
                self.home.config_changed(&config);
                self.lang = config.language.resolve(system_language());
                self.settings_status = Some(tr(self.lang, Msg::SettingsSaved).into());
                Some(HomeEffect::ConfigChanged(config))
            }
            Err(err) => {
                self.settings_status = Some(text_with(self.lang, Msg::SaveFailed, &err));
                None
            }
        }
    }

    /// Recalcula a prévia do nome de arquivo a partir do rascunho atual.
    /// Input: `stamp` | Output: efeito colateral em `preview`; vazio sem rascunho.
    fn refresh_preview(&mut self, stamp: &Stamp) {
        self.preview = match &self.settings {
            Some(draft) => draft
                .file_name_preview(stamp)
                .map_err(|e| file_name_error_text(self.lang, &e)),
            None => Ok(String::new()),
        };
    }

    /// Monta a tela inicial: ações de captura, atalhos de importação, recentes e mensagem.
    /// Input: `&self` | Output: coluna Iced da tela inicial.
    fn home_panel(&self) -> Column<'_, HomeViewMessage> {
        let mut panel = Column::new()
            .spacing(12)
            .padding(16)
            .push(self.action_row())
            .push(self.import_row());
        if drop_supported() {
            panel = panel.push(text(tr(self.lang, Msg::DropHint)).size(12));
        }
        panel = panel.push(self.recent_list());
        if let Some(status) = &self.status {
            panel = panel.push(text(status.as_str()).size(13));
        }
        panel
    }

    /// Monta a linha com o botão de captura, a lista de modos, a de atraso e o botão de gravar.
    /// Input: `&self` | Output: linha Iced com as ações de captura.
    fn action_row(&self) -> Row<'_, HomeViewMessage> {
        let lang = self.lang;
        let modes: Vec<Choice<CaptureMode>> = choices(HOME_MODES, |mode| mode_text(lang, mode));
        let delays: Vec<Choice<u8>> = choices(VALID_DELAY_SECS, |secs| delay_text(lang, secs));
        let mode = Choice::new(self.home.mode(), mode_text(lang, self.home.mode()));
        let delay = Choice::new(
            self.home.delay_secs(),
            delay_text(lang, self.home.delay_secs()),
        );
        row![
            with_tip(
                action_button(tr(lang, Msg::New), HomeMessage::New),
                tr(lang, Msg::TipNew),
            ),
            pick_list(modes, Some(mode), |choice| {
                HomeViewMessage::Home(HomeMessage::SelectMode(choice.value))
            }),
            pick_list(delays, Some(delay), |choice| {
                HomeViewMessage::Home(HomeMessage::SelectDelay(choice.value))
            }),
            with_tip(
                action_button(tr(lang, Msg::Record), HomeMessage::Record),
                tr(lang, Msg::TipRecord),
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
    }

    /// Monta a linha com abrir arquivo, colar, histórico e ajustes, desativando o que a plataforma
    /// não oferece.
    /// Input: `&self` | Output: linha Iced com os atalhos de importação e navegação.
    fn import_row(&self) -> Row<'_, HomeViewMessage> {
        let lang = self.lang;
        let line = row![
            with_tip(
                import_button(
                    tr(lang, Msg::OpenFile),
                    HomeMessage::OpenFile,
                    image_sources::open_file_supported(),
                ),
                tr(lang, Msg::TipOpenFile),
            ),
            unavailable_note(image_sources::open_file_supported()),
            with_tip(
                import_button(
                    tr(lang, Msg::Paste),
                    HomeMessage::Paste,
                    image_sources::paste_supported(),
                ),
                tr(lang, Msg::TipPaste),
            ),
            unavailable_note(image_sources::paste_supported()),
            with_tip(
                action_button(tr(lang, Msg::History), HomeMessage::OpenHistory),
                tr(lang, Msg::TipHistory),
            ),
            with_tip(
                action_button(tr(lang, Msg::Settings), HomeMessage::OpenSettings),
                tr(lang, Msg::TipSettings),
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        line
    }

    /// Monta a lista de capturas recentes, respeitando o modo privado.
    /// Input: `&self` | Output: coluna Iced com o título e os botões das recentes.
    fn recent_list(&self) -> Column<'_, HomeViewMessage> {
        let lang = self.lang;
        let mut list = Column::new()
            .spacing(6)
            .push(text(tr(lang, Msg::Recents)).size(16));
        if self.home.is_private() {
            return list.push(text(tr(lang, Msg::RecentsHiddenPrivate)).size(13));
        }
        let recents = self.home.recents();
        if recents.is_empty() {
            return list.push(text(tr(lang, Msg::NoRecents)).size(13));
        }
        for item in recents.iter().take(MAX_RECENTS) {
            let label = format!("{} — {}", file_name_of(item), item.label);
            list = list.push(button(text(label).size(13)).padding([6, 12]).on_press(
                HomeViewMessage::Home(HomeMessage::OpenRecent(item.path.clone())),
            ));
        }
        list
    }

    /// Monta o painel de Ajustes rolável, com todos os campos do rascunho e o rodapé de ações.
    /// Input: `draft` com o rascunho aberto | Output: coluna Iced com o painel rolável dentro.
    fn settings_panel(&self, draft: &SettingsDraft) -> Column<'_, HomeViewMessage> {
        let lang = self.lang;
        let current = draft.current();
        let panel = Column::new()
            .spacing(12)
            .padding(16)
            .push(setting_row(
                tr(lang, Msg::CaptureTiming),
                self.timing_picker(current),
            ))
            .push(self.overlay_row(current))
            .push(setting_row(
                tr(lang, Msg::AfterCapture),
                self.after_picker(current),
            ))
            .push(setting_row(
                tr(lang, Msg::SaveFolder),
                self.save_dir_row(current),
            ))
            .push(setting_row(
                tr(lang, Msg::FileName),
                self.file_name_row(current),
            ))
            .push(self.format_row(current))
            .push(setting_row(
                tr(lang, Msg::Theme),
                self.theme_picker(current),
            ))
            .push(setting_row(
                tr(lang, Msg::Language),
                self.language_picker(current),
            ))
            .push(self.private_row(current))
            .push(setting_row(
                tr(lang, Msg::Notifications),
                toggler(current.notify)
                    .on_toggle(|on| HomeViewMessage::Edit(SettingsEdit::Notify(on))),
            ))
            .push(self.settings_footer(draft));
        Column::new().push(scrollable(panel).height(Length::Fill))
    }

    /// Monta a lista suspensa de temporizações da captura.
    /// Input: `current` com as preferências exibidas | Output: `Element` com o `pick_list`.
    fn timing_picker(&self, current: &AppConfig) -> Element<'_, HomeViewMessage> {
        let lang = self.lang;
        let options: Vec<Choice<TimingPreference>> =
            choices(TIMING_CHOICES, |value| timing_text(lang, value));
        let selected = Choice::new(current.timing, timing_text(lang, current.timing));
        pick_list(options, Some(selected), |choice| {
            HomeViewMessage::Edit(SettingsEdit::Timing(choice.value))
        })
        .into()
    }

    /// Monta a lista suspensa de destinos após a captura.
    /// Input: `current` com as preferências exibidas | Output: `Element` com o `pick_list`.
    fn after_picker(&self, current: &AppConfig) -> Element<'_, HomeViewMessage> {
        let lang = self.lang;
        let options: Vec<Choice<Option<AfterCapture>>> =
            choices(AFTER_CHOICES, |value| after_text(lang, value));
        let selected = Choice::new(
            current.after_capture,
            after_text(lang, current.after_capture),
        );
        pick_list(options, Some(selected), |choice| {
            HomeViewMessage::Edit(SettingsEdit::AfterCapture(choice.value))
        })
        .into()
    }

    /// Monta a lista suspensa de preferências de tema.
    /// Input: `current` com as preferências exibidas | Output: `Element` com o `pick_list`.
    fn theme_picker(&self, current: &AppConfig) -> Element<'_, HomeViewMessage> {
        let lang = self.lang;
        let options: Vec<Choice<ThemePreference>> =
            choices(THEME_CHOICES, |value| theme_text(lang, value));
        let selected = Choice::new(current.theme, theme_text(lang, current.theme));
        pick_list(options, Some(selected), |choice| {
            HomeViewMessage::Edit(SettingsEdit::Theme(choice.value))
        })
        .into()
    }

    /// Monta a lista suspensa de preferências de idioma.
    /// Input: `current` com as preferências exibidas | Output: `Element` com o `pick_list`.
    fn language_picker(&self, current: &AppConfig) -> Element<'_, HomeViewMessage> {
        let lang = self.lang;
        let options: Vec<Choice<LanguagePreference>> =
            choices(LANGUAGE_CHOICES, |pref| language_text(lang, pref));
        let selected = Choice::new(current.language, language_text(lang, current.language));
        pick_list(options, Some(selected), |choice| {
            HomeViewMessage::Edit(SettingsEdit::Language(choice.value))
        })
        .into()
    }

    /// Monta a linha do escurecimento do seletor com o controle deslizante e o valor em porcentagem.
    /// Input: `current` com as preferências exibidas | Output: linha Iced do escurecimento.
    fn overlay_row(&self, current: &AppConfig) -> Row<'_, HomeViewMessage> {
        let lang = self.lang;
        row![
            text(tr(lang, Msg::OverlayOpacity)).size(14),
            slider(0..=MAX_OVERLAY_OPACITY, current.overlay_opacity, |value| {
                HomeViewMessage::Edit(SettingsEdit::OverlayOpacity(value))
            })
            .width(Length::Fill),
            text(format!("{}%", current.overlay_opacity)).size(13),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
    }

    /// Monta a linha do formato de imagem, com a qualidade JPEG quando o formato é JPEG.
    /// Input: `current` com as preferências exibidas | Output: linha Iced do formato.
    fn format_row(&self, current: &AppConfig) -> Row<'_, HomeViewMessage> {
        let lang = self.lang;
        let options: Vec<Choice<ImageFormat>> = choices(FORMAT_CHOICES, format_label);
        let selected = Choice::new(current.image_format, format_label(current.image_format));
        let formats = pick_list(options, Some(selected), |choice| {
            HomeViewMessage::Edit(SettingsEdit::ImageFormat(choice.value))
        });
        match current.image_format {
            ImageFormat::Jpeg => row![
                text(tr(lang, Msg::Format)).size(14),
                formats,
                slider(1..=100, current.jpeg_quality, |value| {
                    HomeViewMessage::Edit(SettingsEdit::JpegQuality(value))
                })
                .width(Length::Fill),
                text(text_with(
                    lang,
                    Msg::Quality,
                    &current.jpeg_quality.to_string()
                ))
                .size(13),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            ImageFormat::Png => row![text(tr(lang, Msg::Format)).size(14), formats]
                .spacing(12)
                .align_y(Alignment::Center),
        }
    }

    /// Monta a linha do modo privado, com a interruptor e a explicação do efeito.
    /// Input: `current` com as preferências exibidas | Output: linha Iced do modo privado.
    fn private_row(&self, current: &AppConfig) -> Row<'_, HomeViewMessage> {
        let lang = self.lang;
        row![
            text(tr(lang, Msg::PrivateMode)).size(14),
            toggler(current.private_mode)
                .on_toggle(|on| { HomeViewMessage::Edit(SettingsEdit::PrivateMode(on)) }),
            text(tr(lang, Msg::PrivateModeHint)).size(11),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
    }

    /// Monta a linha do diretório de salvamento, com a escolha pelo portal e a volta ao padrão.
    /// Input: `current` com as preferências exibidas | Output: linha Iced da pasta de salvamento.
    fn save_dir_row(&self, current: &AppConfig) -> Row<'_, HomeViewMessage> {
        let lang = self.lang;
        let dir = match &current.save_dir {
            Some(path) => path.display().to_string(),
            None => tr(lang, Msg::DefaultSaveDir).to_string(),
        };
        row![
            text(dir).size(13),
            panel_button_maybe(
                tr(lang, Msg::Choose),
                HomeViewMessage::PickSaveDir,
                image_sources::open_file_supported(),
            ),
            panel_button(
                tr(lang, Msg::UseDefault),
                HomeViewMessage::Edit(SettingsEdit::SaveDir(None)),
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center)
    }

    /// Monta a coluna do padrão do nome de arquivo com o campo e a prévia do nome resultante.
    /// Input: `current` com as preferências exibidas | Output: coluna Iced com campo e prévia.
    fn file_name_row(&self, current: &AppConfig) -> Column<'_, HomeViewMessage> {
        let lang = self.lang;
        let input =
            text_input("Snip_{date}_{time}", &current.file_name_pattern).on_input(|value| {
                HomeViewMessage::Edit(SettingsEdit::FileNamePattern(value.to_string()))
            });
        let preview = match &self.preview {
            Ok(name) => text(text_with(lang, Msg::FileNameExample, name)).size(12),
            Err(message) => text(message.as_str()).size(12),
        };
        Column::new().spacing(6).push(input).push(preview)
    }

    /// Monta o rodapé do painel: salvar, restaurar padrões, voltar e a mensagem do painel.
    /// Input: `draft` com o rascunho aberto | Output: coluna Iced do rodapé.
    fn settings_footer(&self, draft: &SettingsDraft) -> Column<'_, HomeViewMessage> {
        let lang = self.lang;
        let footer = row![
            panel_button_maybe(
                tr(lang, Msg::Save),
                HomeViewMessage::SaveSettings,
                draft.is_dirty(),
            ),
            panel_button(
                tr(lang, Msg::RestoreDefaults),
                HomeViewMessage::RestoreDefaults
            ),
            panel_button(tr(lang, Msg::Back), HomeViewMessage::CloseSettings),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        let mut panel_footer = Column::new().spacing(6).push(footer);
        if let Some(status) = &self.settings_status {
            panel_footer = panel_footer.push(text(status.as_str()).size(13));
        }
        panel_footer
    }
}

/// Opção exibida nas listas suspensas da interface, com o valor e o rótulo no idioma ativo.
/// Armazena: `value` e `label` | Principais métodos: `new` e `Display`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Choice<T> {
    /// Valor guardado na opção.
    value: T,
    /// Rótulo exibido ao usuário na lista suspensa.
    label: String,
}

impl<T> Choice<T> {
    /// Monta uma opção a partir do valor e do rótulo.
    /// Input: `value` e `label` | Output: `Choice` com o rótulo convertido em texto.
    fn new(value: T, label: impl Into<String>) -> Self {
        Self {
            value,
            label: label.into(),
        }
    }
}

impl<T> std::fmt::Display for Choice<T> {
    /// Escreve o rótulo da opção, que é o que a lista suspensa mostra.
    /// Input: `f` formatador | Output: `std::fmt::Result`
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.label)
    }
}

/// Converte valores do núcleo em opções com rótulo, na ordem dada.
/// Input: `values` e a função de rótulo | Output: `Vec<Choice<T>>`.
fn choices<T: Copy, S: Into<String>>(
    values: impl IntoIterator<Item = T>,
    label: impl Fn(T) -> S,
) -> Vec<Choice<T>> {
    values
        .into_iter()
        .map(|value| {
            let text = label(value);
            Choice::new(value, text)
        })
        .collect()
}

/// Devolve o nome de arquivo de uma captura recente, com reserva quando o nome não é texto.
/// Input: `item` da lista de recentes | Output: nome de arquivo legível.
fn file_name_of(item: &RecentItem) -> String {
    item.path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("captura")
        .to_string()
}

/// Monta um botão da tela inicial a partir de uma mensagem do núcleo.
/// Input: `label` e `msg` da tela inicial | Output: botão Iced com `on_press`.
fn action_button<'a>(label: &'a str, msg: HomeMessage) -> Button<'a, HomeViewMessage> {
    button(text(label).size(13))
        .padding([6, 12])
        .on_press(HomeViewMessage::Home(msg))
}

/// Monta um botão do painel de Ajustes com `on_press`.
/// Input: `label` e `msg` do painel | Output: botão Iced com `on_press`.
fn panel_button<'a>(label: &'a str, msg: HomeViewMessage) -> Button<'a, HomeViewMessage> {
    button(text(label).size(13)).padding([6, 12]).on_press(msg)
}

/// Monta um botão do painel de Ajustes, desativado quando `active` é falso.
/// Input: `label`, `msg` do painel e `active` | Output: botão Iced com ou sem `on_press`.
fn panel_button_maybe<'a>(
    label: &'a str,
    msg: HomeViewMessage,
    active: bool,
) -> Button<'a, HomeViewMessage> {
    button(text(label).size(13))
        .padding([6, 12])
        .on_press_maybe(active.then_some(msg))
}

/// Monta um botão de importação da tela inicial, desativado quando a plataforma não o suporta.
/// Input: `label`, `msg` da tela inicial e `supported` | Output: botão Iced com ou sem `on_press`.
fn import_button<'a>(
    label: &'a str,
    msg: HomeMessage,
    supported: bool,
) -> Button<'a, HomeViewMessage> {
    button(text(label).size(13))
        .padding([6, 12])
        .on_press_maybe(supported.then_some(HomeViewMessage::Home(msg)))
}

/// Monta o aviso de indisponibilidade ao lado de um botão desativado.
/// Input: `supported` da ação | Output: `Element` vazio quando a ação está disponível.
fn unavailable_note<'a>(supported: bool) -> Element<'a, HomeViewMessage> {
    if supported {
        return row![].into();
    }
    text(image_sources::UNAVAILABLE).size(11).into()
}

/// Diz se a janela Iced recebe arquivos soltos: o `winit` 0.30 só entrega `FileDropped` no X11,
/// no Windows e no macOS, não no Wayland.
/// Input: nenhum | Output: `false` no Linux com `WAYLAND_DISPLAY` definido; `true` nos demais.
fn drop_supported() -> bool {
    !(cfg!(target_os = "linux") && std::env::var_os("WAYLAND_DISPLAY").is_some())
}

/// Envolve um botão com a dica exibida ao passar o mouse, abaixo dele.
/// Input: `content` (o botão) e `tip` com o texto da dica | Output: `Element` com o `tooltip`.
fn with_tip<'a>(
    content: impl Into<Element<'a, HomeViewMessage>>,
    tip: &'a str,
) -> Element<'a, HomeViewMessage> {
    tooltip(
        content,
        container(text(tip).size(12))
            .padding(6)
            .style(container::rounded_box),
        tooltip::Position::Bottom,
    )
    .into()
}

/// Linha de um campo do painel: rótulo à esquerda e controle à direita.
/// Input: `label` e `control` | Output: linha Iced com os dois elementos.
fn setting_row<'a>(
    label: &'a str,
    control: impl Into<Element<'a, HomeViewMessage>>,
) -> Row<'a, HomeViewMessage> {
    let control: Element<'a, HomeViewMessage> = control.into();
    row![text(label).size(14), control]
        .spacing(12)
        .align_y(Alignment::Center)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Confirma que o estado nasce com o painel fechado e sem mensagens.
    /// Input: nenhum | Output: efeito colateral: asserções.
    #[test]
    fn new_starts_with_closed_settings() {
        let screen = HomeScreen::new(&AppConfig::default(), None, Vec::new());
        assert!(screen.settings.is_none());
        assert!(screen.status.is_none());
        assert!(screen.settings_status.is_none());
        assert_eq!(screen.preview, Ok(String::new()));
    }

    /// Confirma que abrir Ajustes cria o rascunho e a prévia do nome de arquivo.
    /// Input: nenhum | Output: efeito colateral: asserções.
    #[test]
    fn open_settings_builds_draft_and_preview() {
        let mut screen = HomeScreen::new(&AppConfig::default(), None, Vec::new());
        let stamp = Stamp {
            year: 2026,
            month: 12,
            day: 21,
            hour: 10,
            minute: 30,
            second: 5,
        };
        let effect = screen.update(HomeViewMessage::Home(HomeMessage::OpenSettings), &stamp);
        assert!(effect.is_none());
        assert!(screen.settings.is_some());
        match &screen.preview {
            Ok(name) => assert!(name.ends_with(".png")),
            Err(message) => panic!("prévia inesperada: {message}"),
        }
    }

    /// Confirma que fechar o painel descarta o rascunho e a mensagem do painel.
    /// Input: nenhum | Output: efeito colateral: asserções.
    #[test]
    fn close_settings_discards_draft() {
        let mut screen = HomeScreen::new(&AppConfig::default(), None, Vec::new());
        let stamp = Stamp {
            year: 2026,
            month: 12,
            day: 21,
            hour: 10,
            minute: 30,
            second: 5,
        };
        let _ = screen.update(HomeViewMessage::Home(HomeMessage::OpenSettings), &stamp);
        assert!(screen
            .update(HomeViewMessage::CloseSettings, &stamp)
            .is_none());
        assert!(screen.settings.is_none());
    }

    /// Confirma que "Novo" vira `StartCapture` com os argumentos da linha de comando.
    /// Input: nenhum | Output: efeito colateral: asserções.
    #[test]
    fn new_capture_emits_child_arguments() {
        let mut screen = HomeScreen::new(&AppConfig::default(), None, Vec::new());
        let stamp = Stamp {
            year: 2026,
            month: 12,
            day: 21,
            hour: 10,
            minute: 30,
            second: 5,
        };
        match screen.update(HomeViewMessage::Home(HomeMessage::New), &stamp) {
            Some(HomeEffect::StartCapture(args)) => assert_eq!(args[0], "--mode"),
            other => panic!("efeito inesperado: {other:?}"),
        }
    }

    /// Confirma que uma edição de campo atualiza a prévia e não emite efeito.
    /// Input: nenhum | Output: efeito colateral: asserções.
    #[test]
    fn edit_updates_preview_without_effect() {
        let mut screen = HomeScreen::new(&AppConfig::default(), None, Vec::new());
        let stamp = Stamp {
            year: 2026,
            month: 12,
            day: 21,
            hour: 10,
            minute: 30,
            second: 5,
        };
        let _ = screen.update(HomeViewMessage::Home(HomeMessage::OpenSettings), &stamp);
        let effect = screen.update(
            HomeViewMessage::Edit(SettingsEdit::FileNamePattern("{foo}".into())),
            &stamp,
        );
        assert!(effect.is_none());
        assert!(screen.preview.is_err());
    }
}

#[cfg(test)]
#[path = "tests/home_settings_acceptance.rs"]
mod home_settings_acceptance;

#[cfg(test)]
#[path = "tests/home_i18n_acceptance.rs"]
mod home_i18n_acceptance;
