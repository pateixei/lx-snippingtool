//! Módulo: `i18n`
//! Objetivos: Centralizar, sem dependências novas, as traduções pt-BR/en da tela inicial e dos Ajustes,
//! detectar o idioma do sistema e resolver a preferência de idioma.
//! Principais itens: `Language`, `LanguagePreference`, `LANGUAGE_CHOICES`, `Msg`, `Msg::ALL`, `text`,
//! `text_with`, `language_from_locale`, `detect_language`, `system_language`, `mode_text`, `timing_text`,
//! `after_text`, `theme_text`, `language_text`, `delay_text`, `age_text` e `file_name_error_text`.
//! Última alteração: 2026-12-21

use serde::{Deserialize, Serialize};

use crate::config::{CaptureMode, ThemePreference, TimingPreference};
use crate::delivery::AfterCapture;
use crate::settings::FileNameError;

/// Idiomas disponíveis na interface.
/// Armazena: variantes `PtBr` e `En` | Principais métodos: `code`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    /// Português do Brasil.
    PtBr,
    /// Inglês.
    En,
}

impl Language {
    /// Devolve o código do idioma para uso em locales e identificadores.
    /// Input: `self` | Output: `"pt-BR"` ou `"en"`.
    pub fn code(self) -> &'static str {
        match self {
            Language::PtBr => "pt-BR",
            Language::En => "en",
        }
    }
}

/// Preferência de idioma persistida e apresentada pelos Ajustes.
/// Armazena: variantes `Auto`, `PtBr` e `En` | Principais métodos: `resolve`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LanguagePreference {
    /// Seguir o idioma detectado no sistema.
    #[default]
    #[serde(rename = "auto")]
    Auto,
    /// Usar sempre português do Brasil.
    #[serde(rename = "pt-BR")]
    PtBr,
    /// Usar sempre inglês.
    #[serde(rename = "en")]
    En,
}

impl LanguagePreference {
    /// Resolve a preferência de idioma com base no idioma detectado no sistema.
    /// Input: `self` e `system` | Output: `system` para `Auto`; `PtBr` ou `En` fixo nos demais casos.
    pub fn resolve(self, system: Language) -> Language {
        match self {
            LanguagePreference::Auto => system,
            LanguagePreference::PtBr => Language::PtBr,
            LanguagePreference::En => Language::En,
        }
    }
}

/// Preferências de idioma exibidas pelos Ajustes, na ordem de apresentação.
pub const LANGUAGE_CHOICES: [LanguagePreference; 3] = [
    LanguagePreference::Auto,
    LanguagePreference::PtBr,
    LanguagePreference::En,
];

/// Chaves do catálogo central de textos da tela inicial e dos Ajustes.
/// Armazena: as 66 variantes da tabela de traduções | Principais métodos: `ALL`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Msg {
    /// Texto da chave `New` no catálogo.
    New,
    /// Texto da chave `Record` no catálogo.
    Record,
    /// Texto da chave `OpenFile` no catálogo.
    OpenFile,
    /// Texto da chave `Paste` no catálogo.
    Paste,
    /// Texto da chave `History` no catálogo.
    History,
    /// Texto da chave `Settings` no catálogo.
    Settings,
    /// Texto da chave `Recents` no catálogo.
    Recents,
    /// Texto da chave `RecentsHiddenPrivate` no catálogo.
    RecentsHiddenPrivate,
    /// Texto da chave `NoRecents` no catálogo.
    NoRecents,
    /// Texto da chave `Back` no catálogo.
    Back,
    /// Texto da chave `RestoreDefaults` no catálogo.
    RestoreDefaults,
    /// Texto da chave `Save` no catálogo.
    Save,
    /// Texto da chave `DefaultsRestored` no catálogo.
    DefaultsRestored,
    /// Texto da chave `SettingsSaved` no catálogo.
    SettingsSaved,
    /// Texto da chave `SaveFailed` no catálogo.
    SaveFailed,
    /// Texto da chave `CaptureTiming` no catálogo.
    CaptureTiming,
    /// Texto da chave `AfterCapture` no catálogo.
    AfterCapture,
    /// Texto da chave `SaveFolder` no catálogo.
    SaveFolder,
    /// Texto da chave `FileName` no catálogo.
    FileName,
    /// Texto da chave `Theme` no catálogo.
    Theme,
    /// Texto da chave `Notifications` no catálogo.
    Notifications,
    /// Texto da chave `OverlayOpacity` no catálogo.
    OverlayOpacity,
    /// Texto da chave `Format` no catálogo.
    Format,
    /// Texto da chave `Quality` no catálogo.
    Quality,
    /// Texto da chave `PrivateMode` no catálogo.
    PrivateMode,
    /// Texto da chave `PrivateModeHint` no catálogo.
    PrivateModeHint,
    /// Texto da chave `Choose` no catálogo.
    Choose,
    /// Texto da chave `UseDefault` no catálogo.
    UseDefault,
    /// Texto da chave `DefaultSaveDir` no catálogo.
    DefaultSaveDir,
    /// Texto da chave `FileNameExample` no catálogo.
    FileNameExample,
    /// Texto da chave `Language` no catálogo.
    Language,
    /// Texto da chave `LanguageAuto` no catálogo.
    LanguageAuto,
    /// Texto da chave `LanguagePtBr` no catálogo.
    LanguagePtBr,
    /// Texto da chave `LanguageEn` no catálogo.
    LanguageEn,
    /// Texto da chave `TimingAuto` no catálogo.
    TimingAuto,
    /// Texto da chave `TimingFrozen` no catálogo.
    TimingFrozen,
    /// Texto da chave `TimingLive` no catálogo.
    TimingLive,
    /// Texto da chave `AfterDefault` no catálogo.
    AfterDefault,
    /// Texto da chave `AfterEdit` no catálogo.
    AfterEdit,
    /// Texto da chave `AfterCopy` no catálogo.
    AfterCopy,
    /// Texto da chave `AfterCopyEdit` no catálogo.
    AfterCopyEdit,
    /// Texto da chave `ThemeSystem` no catálogo.
    ThemeSystem,
    /// Texto da chave `ThemeLight` no catálogo.
    ThemeLight,
    /// Texto da chave `ThemeDark` no catálogo.
    ThemeDark,
    /// Texto da chave `ModeRect` no catálogo.
    ModeRect,
    /// Texto da chave `ModeFreeform` no catálogo.
    ModeFreeform,
    /// Texto da chave `ModeWindow` no catálogo.
    ModeWindow,
    /// Texto da chave `ModeFullscreen` no catálogo.
    ModeFullscreen,
    /// Texto da chave `ModeRecord` no catálogo.
    ModeRecord,
    /// Texto da chave `DelayNone` no catálogo.
    DelayNone,
    /// Texto da chave `DelaySeconds` no catálogo.
    DelaySeconds,
    /// Texto da chave `AgeJustNow` no catálogo.
    AgeJustNow,
    /// Texto da chave `AgeMinutes` no catálogo.
    AgeMinutes,
    /// Texto da chave `AgeHours` no catálogo.
    AgeHours,
    /// Texto da chave `AgeOneDay` no catálogo.
    AgeOneDay,
    /// Texto da chave `AgeDays` no catálogo.
    AgeDays,
    /// Texto da chave `FileNameEmpty` no catálogo.
    FileNameEmpty,
    /// Texto da chave `FileNameUnknownToken` no catálogo.
    FileNameUnknownToken,
    /// Texto da chave `TipOpenFile` no catálogo.
    TipOpenFile,
    /// Texto da chave `TipPaste` no catálogo.
    TipPaste,
    /// Texto da chave `TipHistory` no catálogo.
    TipHistory,
    /// Texto da chave `TipSettings` no catálogo.
    TipSettings,
    /// Texto da chave `TipNew` no catálogo.
    TipNew,
    /// Texto da chave `TipRecord` no catálogo.
    TipRecord,
    /// Texto da chave `DropHint` no catálogo.
    DropHint,
    /// Texto da chave `UnsupportedFile` no catálogo.
    UnsupportedFile,
}

impl Msg {
    /// Lista todas as chaves do catálogo, uma única vez e na ordem da tabela.
    pub const ALL: [Msg; 66] = [
        Msg::New,
        Msg::Record,
        Msg::OpenFile,
        Msg::Paste,
        Msg::History,
        Msg::Settings,
        Msg::Recents,
        Msg::RecentsHiddenPrivate,
        Msg::NoRecents,
        Msg::Back,
        Msg::RestoreDefaults,
        Msg::Save,
        Msg::DefaultsRestored,
        Msg::SettingsSaved,
        Msg::SaveFailed,
        Msg::CaptureTiming,
        Msg::AfterCapture,
        Msg::SaveFolder,
        Msg::FileName,
        Msg::Theme,
        Msg::Notifications,
        Msg::OverlayOpacity,
        Msg::Format,
        Msg::Quality,
        Msg::PrivateMode,
        Msg::PrivateModeHint,
        Msg::Choose,
        Msg::UseDefault,
        Msg::DefaultSaveDir,
        Msg::FileNameExample,
        Msg::Language,
        Msg::LanguageAuto,
        Msg::LanguagePtBr,
        Msg::LanguageEn,
        Msg::TimingAuto,
        Msg::TimingFrozen,
        Msg::TimingLive,
        Msg::AfterDefault,
        Msg::AfterEdit,
        Msg::AfterCopy,
        Msg::AfterCopyEdit,
        Msg::ThemeSystem,
        Msg::ThemeLight,
        Msg::ThemeDark,
        Msg::ModeRect,
        Msg::ModeFreeform,
        Msg::ModeWindow,
        Msg::ModeFullscreen,
        Msg::ModeRecord,
        Msg::DelayNone,
        Msg::DelaySeconds,
        Msg::AgeJustNow,
        Msg::AgeMinutes,
        Msg::AgeHours,
        Msg::AgeOneDay,
        Msg::AgeDays,
        Msg::FileNameEmpty,
        Msg::FileNameUnknownToken,
        Msg::TipOpenFile,
        Msg::TipPaste,
        Msg::TipHistory,
        Msg::TipSettings,
        Msg::TipNew,
        Msg::TipRecord,
        Msg::DropHint,
        Msg::UnsupportedFile,
    ];
}

/// Devolve o texto estático de uma chave no idioma pt-BR.
/// Input: `msg` chave do catálogo | Output: texto pt-BR, podendo conter `{0}`.
fn pt(msg: Msg) -> &'static str {
    match msg {
        Msg::New => "Novo",
        Msg::Record => "Gravar",
        Msg::OpenFile => "Abrir arquivo",
        Msg::Paste => "Colar",
        Msg::History => "Histórico",
        Msg::Settings => "Ajustes",
        Msg::Recents => "Recentes",
        Msg::RecentsHiddenPrivate => "Modo privado: recentes ocultos.",
        Msg::NoRecents => "Nenhuma captura recente.",
        Msg::Back => "Voltar",
        Msg::RestoreDefaults => "Restaurar padrões",
        Msg::Save => "Salvar",
        Msg::DefaultsRestored => "Padrões restaurados. Clique em Salvar para gravar.",
        Msg::SettingsSaved => "Ajustes salvos.",
        Msg::SaveFailed => "Não foi possível salvar: {0}",
        Msg::CaptureTiming => "Momento da captura",
        Msg::AfterCapture => "Depois da captura",
        Msg::SaveFolder => "Pasta de salvamento",
        Msg::FileName => "Nome do arquivo",
        Msg::Theme => "Tema",
        Msg::Notifications => "Notificações",
        Msg::OverlayOpacity => "Escurecimento do seletor",
        Msg::Format => "Formato",
        Msg::Quality => "Qualidade {0}",
        Msg::PrivateMode => "Modo privado",
        Msg::PrivateModeHint => "Não grava capturas no histórico e oculta recentes. Salvar e copiar continuam disponíveis.",
        Msg::Choose => "Escolher…",
        Msg::UseDefault => "Usar padrão",
        Msg::DefaultSaveDir => "Padrão (Imagens/Screenshots)",
        Msg::FileNameExample => "Exemplo: {0}",
        Msg::Language => "Idioma",
        Msg::LanguageAuto => "Automático (do sistema)",
        Msg::LanguagePtBr => "Português (Brasil)",
        Msg::LanguageEn => "English",
        Msg::TimingAuto => "Automático",
        Msg::TimingFrozen => "Congelar a tela",
        Msg::TimingLive => "Ao vivo (experimental)",
        Msg::AfterDefault => "Padrão do ponto de entrada",
        Msg::AfterEdit => "Abrir no editor",
        Msg::AfterCopy => "Copiar",
        Msg::AfterCopyEdit => "Copiar e abrir no editor",
        Msg::ThemeSystem => "Seguir o sistema",
        Msg::ThemeLight => "Claro",
        Msg::ThemeDark => "Escuro",
        Msg::ModeRect => "Retângulo",
        Msg::ModeFreeform => "Forma livre",
        Msg::ModeWindow => "Janela",
        Msg::ModeFullscreen => "Tela inteira",
        Msg::ModeRecord => "Gravar tela",
        Msg::DelayNone => "Sem atraso",
        Msg::DelaySeconds => "{0} segundos",
        Msg::AgeJustNow => "agora há pouco",
        Msg::AgeMinutes => "há {0} min",
        Msg::AgeHours => "há {0} h",
        Msg::AgeOneDay => "há 1 dia",
        Msg::AgeDays => "há {0} dias",
        Msg::FileNameEmpty => "O nome do arquivo ficou vazio.",
        Msg::FileNameUnknownToken => "Marcador desconhecido: {{0}}. Use {date}, {time}, {year}, {month}, {day}, {hour}, {minute} ou {second}.",
        Msg::TipOpenFile => "Abrir uma imagem PNG ou JPEG (Ctrl+O)",
        Msg::TipPaste => "Colar a imagem da área de transferência (Ctrl+V)",
        Msg::TipHistory => "Ver as capturas salvas no histórico",
        Msg::TipSettings => "Abrir as preferências do aplicativo",
        Msg::TipNew => "Capturar com o modo e o atraso escolhidos",
        Msg::TipRecord => "Gravar um vídeo da tela",
        Msg::DropHint => "Ou arraste uma imagem PNG ou JPEG para esta janela.",
        Msg::UnsupportedFile => "Formato não suportado (use PNG ou JPEG).",
    }
}

/// Devolve o texto estático de uma chave no idioma inglês.
/// Input: `msg` chave do catálogo | Output: texto inglês, podendo conter `{0}`.
fn en(msg: Msg) -> &'static str {
    match msg {
        Msg::New => "New",
        Msg::Record => "Record",
        Msg::OpenFile => "Open file",
        Msg::Paste => "Paste",
        Msg::History => "History",
        Msg::Settings => "Settings",
        Msg::Recents => "Recent",
        Msg::RecentsHiddenPrivate => "Private mode: recent snips hidden.",
        Msg::NoRecents => "No recent snips.",
        Msg::Back => "Back",
        Msg::RestoreDefaults => "Restore defaults",
        Msg::Save => "Save",
        Msg::DefaultsRestored => "Defaults restored. Click Save to keep them.",
        Msg::SettingsSaved => "Settings saved.",
        Msg::SaveFailed => "Could not save: {0}",
        Msg::CaptureTiming => "Capture timing",
        Msg::AfterCapture => "After capture",
        Msg::SaveFolder => "Save folder",
        Msg::FileName => "File name",
        Msg::Theme => "Theme",
        Msg::Notifications => "Notifications",
        Msg::OverlayOpacity => "Selection dimming",
        Msg::Format => "Format",
        Msg::Quality => "Quality {0}",
        Msg::PrivateMode => "Private mode",
        Msg::PrivateModeHint => "Snips are not saved to history and recent snips are hidden. Save and copy still work.",
        Msg::Choose => "Choose…",
        Msg::UseDefault => "Use default",
        Msg::DefaultSaveDir => "Default (Pictures/Screenshots)",
        Msg::FileNameExample => "Example: {0}",
        Msg::Language => "Language",
        Msg::LanguageAuto => "Automatic (system)",
        Msg::LanguagePtBr => "Português (Brasil)",
        Msg::LanguageEn => "English",
        Msg::TimingAuto => "Automatic",
        Msg::TimingFrozen => "Freeze the screen",
        Msg::TimingLive => "Live (experimental)",
        Msg::AfterDefault => "Entry point default",
        Msg::AfterEdit => "Open in the editor",
        Msg::AfterCopy => "Copy",
        Msg::AfterCopyEdit => "Copy and open in the editor",
        Msg::ThemeSystem => "Follow the system",
        Msg::ThemeLight => "Light",
        Msg::ThemeDark => "Dark",
        Msg::ModeRect => "Rectangle",
        Msg::ModeFreeform => "Freeform",
        Msg::ModeWindow => "Window",
        Msg::ModeFullscreen => "Full screen",
        Msg::ModeRecord => "Record screen",
        Msg::DelayNone => "No delay",
        Msg::DelaySeconds => "{0} seconds",
        Msg::AgeJustNow => "just now",
        Msg::AgeMinutes => "{0} min ago",
        Msg::AgeHours => "{0} h ago",
        Msg::AgeOneDay => "1 day ago",
        Msg::AgeDays => "{0} days ago",
        Msg::FileNameEmpty => "The file name is empty.",
        Msg::FileNameUnknownToken => "Unknown placeholder: {{0}}. Use {date}, {time}, {year}, {month}, {day}, {hour}, {minute} or {second}.",
        Msg::TipOpenFile => "Open a PNG or JPEG image (Ctrl+O)",
        Msg::TipPaste => "Paste the image from the clipboard (Ctrl+V)",
        Msg::TipHistory => "Browse the snips saved in history",
        Msg::TipSettings => "Open the app preferences",
        Msg::TipNew => "Snip with the chosen mode and delay",
        Msg::TipRecord => "Record a video of the screen",
        Msg::DropHint => "Or drop a PNG or JPEG image on this window.",
        Msg::UnsupportedFile => "Unsupported format (use PNG or JPEG).",
    }
}

/// Devolve o texto de uma chave no idioma escolhido.
/// Input: `lang` idioma e `msg` chave do catálogo | Output: texto estático, podendo conter `{0}`.
pub fn text(lang: Language, msg: Msg) -> &'static str {
    match lang {
        Language::PtBr => pt(msg),
        Language::En => en(msg),
    }
}

/// Substitui todos os marcadores `{0}` de uma chave pelo argumento informado.
/// Input: `lang` idioma, `msg` chave e `arg` valor do marcador |
/// Output: texto com todos os marcadores `{0}` substituídos; textos sem marcador saem iguais.
pub fn text_with(lang: Language, msg: Msg, arg: &str) -> String {
    text(lang, msg).replace("{0}", arg)
}

/// Converte um valor de locale em idioma, tratando valores vazios como ausência de decisão.
/// Input: `value` valor bruto de uma variável de locale |
/// Output: `None` quando vazio; `Some(PtBr)` quando começa com `pt`; `Some(En)` para os demais valores.
pub fn language_from_locale(value: &str) -> Option<Language> {
    let normalized = value.trim().to_ascii_lowercase();
    if normalized.is_empty() {
        None
    } else if normalized.starts_with("pt") {
        Some(Language::PtBr)
    } else {
        Some(Language::En)
    }
}

/// Detecta o idioma pela precedência POSIX de `LC_ALL`, `LC_MESSAGES` e `LANG`.
/// Input: `get` leitura de uma variável de ambiente pelo nome |
/// Output: idioma da primeira variável presente com locale válido; `En` quando nenhuma decide.
pub fn detect_language(get: impl Fn(&str) -> Option<String>) -> Language {
    for name in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Some(lang) = get(name).and_then(|value| language_from_locale(&value)) {
            return lang;
        }
    }
    Language::En
}

/// Detecta o idioma do sistema pelas variáveis de locale do processo.
/// Input: nenhum | Output: idioma detectado; `En` quando nenhuma variável decide.
pub fn system_language() -> Language {
    detect_language(|name| std::env::var(name).ok())
}

/// Devolve o rótulo de um modo de captura.
/// Input: `lang` idioma e `mode` modo de captura | Output: texto estático traduzido.
pub fn mode_text(lang: Language, mode: CaptureMode) -> &'static str {
    let msg = match mode {
        CaptureMode::Rect => Msg::ModeRect,
        CaptureMode::Freeform => Msg::ModeFreeform,
        CaptureMode::Window => Msg::ModeWindow,
        CaptureMode::Fullscreen => Msg::ModeFullscreen,
        CaptureMode::Record => Msg::ModeRecord,
    };
    text(lang, msg)
}

/// Devolve o rótulo de uma preferência de temporização da captura.
/// Input: `lang` idioma e `timing` preferência de temporização | Output: texto estático traduzido.
pub fn timing_text(lang: Language, timing: TimingPreference) -> &'static str {
    let msg = match timing {
        TimingPreference::Auto => Msg::TimingAuto,
        TimingPreference::Frozen => Msg::TimingFrozen,
        TimingPreference::Live => Msg::TimingLive,
    };
    text(lang, msg)
}

/// Devolve o rótulo da ação depois da captura.
/// Input: `lang` idioma e `after` destino opcional depois da captura |
/// Output: texto estático traduzido; `None` usa o padrão do ponto de entrada.
pub fn after_text(lang: Language, after: Option<AfterCapture>) -> &'static str {
    let msg = match after {
        None => Msg::AfterDefault,
        Some(AfterCapture::Edit) => Msg::AfterEdit,
        Some(AfterCapture::Copy) => Msg::AfterCopy,
        Some(AfterCapture::CopyEdit) => Msg::AfterCopyEdit,
    };
    text(lang, msg)
}

/// Devolve o rótulo de uma preferência de tema.
/// Input: `lang` idioma e `theme` preferência de tema | Output: texto estático traduzido.
pub fn theme_text(lang: Language, theme: ThemePreference) -> &'static str {
    let msg = match theme {
        ThemePreference::System => Msg::ThemeSystem,
        ThemePreference::Light => Msg::ThemeLight,
        ThemePreference::Dark => Msg::ThemeDark,
    };
    text(lang, msg)
}

/// Devolve o rótulo de uma preferência de idioma.
/// Input: `lang` idioma dos rótulos e `pref` preferência de idioma |
/// Output: texto estático traduzido.
pub fn language_text(lang: Language, pref: LanguagePreference) -> &'static str {
    let msg = match pref {
        LanguagePreference::Auto => Msg::LanguageAuto,
        LanguagePreference::PtBr => Msg::LanguagePtBr,
        LanguagePreference::En => Msg::LanguageEn,
    };
    text(lang, msg)
}

/// Formata um atraso em segundos para exibição.
/// Input: `lang` idioma e `secs` atraso em segundos |
/// Output: texto de ausência de atraso para zero ou texto de segundos com o argumento substituído.
pub fn delay_text(lang: Language, secs: u8) -> String {
    if secs == 0 {
        text(lang, Msg::DelayNone).to_string()
    } else {
        text_with(lang, Msg::DelaySeconds, &secs.to_string())
    }
}

/// Formata uma idade em segundos para exibição.
/// Input: `lang` idioma e `age_secs` idade em segundos |
/// Output: texto de idade em minutos, horas ou dias, ou texto de captura recém realizada.
pub fn age_text(lang: Language, age_secs: u64) -> String {
    if age_secs < 60 {
        text(lang, Msg::AgeJustNow).to_string()
    } else if age_secs < 3_600 {
        text_with(lang, Msg::AgeMinutes, &(age_secs / 60).to_string())
    } else if age_secs < 86_400 {
        text_with(lang, Msg::AgeHours, &(age_secs / 3_600).to_string())
    } else {
        let days = age_secs / 86_400;
        if days == 1 {
            text(lang, Msg::AgeOneDay).to_string()
        } else {
            text_with(lang, Msg::AgeDays, &days.to_string())
        }
    }
}

/// Traduz um erro na geração do nome do arquivo.
/// Input: `lang` idioma e `err` erro de nome de arquivo |
/// Output: texto traduzido, com o token desconhecido substituído quando aplicável.
pub fn file_name_error_text(lang: Language, err: &FileNameError) -> String {
    match err {
        FileNameError::Empty => text(lang, Msg::FileNameEmpty).to_string(),
        FileNameError::UnknownToken(token) => text_with(lang, Msg::FileNameUnknownToken, token),
    }
}
