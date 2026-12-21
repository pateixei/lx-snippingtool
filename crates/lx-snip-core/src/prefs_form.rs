//! Módulo: `prefs_form`
//! Objetivos: Manter o rascunho editável do formulário de Ajustes sem qualquer E/S: aplicar edição
//! por campo sobre os valores exibidos, comparar com o último valor gravado para saber se há
//! alteração pendente, cancelar e restaurar padrões, pré-visualizar e validar o padrão de nome de
//! arquivo e oferecer as opções e os rótulos em português exibidos pela interface.
//! Principais itens: `SettingsEdit`, `SettingsDraft`, `TIMING_CHOICES`, `AFTER_CHOICES`,
//! `THEME_CHOICES`, `FORMAT_CHOICES`, `timing_label`, `after_label`, `theme_label`, `format_label`,
//! `delay_label` e `describe_file_name_error`.
//! Última alteração: 2026-12-21

use std::path::PathBuf;

use crate::config::{
    AppConfig, ImageFormat, ThemePreference, TimingPreference, MAX_OVERLAY_OPACITY,
};
use crate::delivery::AfterCapture;
use crate::i18n::LanguagePreference;
use crate::settings::{file_name_with_extension, FileNameError, Stamp};

/// Limites aceitos para a qualidade JPEG exibida no formulário.
const JPEG_QUALITY_MIN: u8 = 1;
const JPEG_QUALITY_MAX: u8 = 100;

/// Texto exibido quando o atraso é `0`.
const DELAY_NONE_LABEL: &str = "Sem atraso";

/// Texto exibido quando o nome de arquivo ficou vazio depois do saneamento.
const EMPTY_FILE_NAME_LABEL: &str = "O nome do arquivo ficou vazio.";

/// Texto base da mensagem de marcador desconhecido; os nomes aceitos vêm depois.
const UNKNOWN_TOKEN_PREFIX: &str = "Marcador desconhecido: {";
const UNKNOWN_TOKEN_SUFFIX: &str =
    "}. Use {date}, {time}, {year}, {month}, {day}, {hour}, {minute} ou {second}.";

/// Temporizações exibidas pelo formulário de Ajustes, na ordem de apresentação.
pub const TIMING_CHOICES: [TimingPreference; 3] = [
    TimingPreference::Auto,
    TimingPreference::Frozen,
    TimingPreference::Live,
];

/// Destinos após a captura exibidos pelo formulário, na ordem de apresentação.
/// `None` representa a opção que mantém o padrão do ponto de entrada.
pub const AFTER_CHOICES: [Option<AfterCapture>; 4] = [
    None,
    Some(AfterCapture::Edit),
    Some(AfterCapture::Copy),
    Some(AfterCapture::CopyEdit),
];

/// Preferências de tema exibidas pelo formulário, na ordem de apresentação.
pub const THEME_CHOICES: [ThemePreference; 3] = [
    ThemePreference::System,
    ThemePreference::Light,
    ThemePreference::Dark,
];

/// Formatos de imagem exibidos pelo formulário, na ordem de apresentação.
pub const FORMAT_CHOICES: [ImageFormat; 2] = [ImageFormat::Png, ImageFormat::Jpeg];

/// Uma alteração de um campo do formulário de Ajustes.
/// Armazena: uma variante por campo do formulário (`Timing`, `OverlayOpacity`, `AfterCapture`,
/// `SaveDir`, `FileNamePattern`, `ImageFormat`, `JpegQuality`, `Theme`, `PrivateMode`, `Notify` e
/// `Language`) | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsEdit {
    /// Nova temporização da captura.
    Timing(TimingPreference),
    /// Nova opacidade do escurecimento do seletor, em porcentagem (limitada ao teto).
    OverlayOpacity(u8),
    /// Novo destino após a captura; `None` mantém o padrão do ponto de entrada.
    AfterCapture(Option<AfterCapture>),
    /// Novo diretório de salvamento; um caminho vazio equivale a `None`.
    SaveDir(Option<PathBuf>),
    /// Novo padrão do nome de arquivo, guardado exatamente como digitado.
    FileNamePattern(String),
    /// Novo formato de imagem das capturas salvas.
    ImageFormat(ImageFormat),
    /// Nova qualidade JPEG, limitada a `1..=100`.
    JpegQuality(u8),
    /// Nova preferência de tema visual.
    Theme(ThemePreference),
    /// Novo estado do modo privado.
    PrivateMode(bool),
    /// Nova preferência de notificação após copiar.
    Notify(bool),
    /// Nova preferência de idioma da interface.
    Language(LanguagePreference),
}

/// Rascunho editável das preferências; só vira arquivo quando o binário grava `validate`.
/// Armazena: `saved` (o último valor gravado ou carregado) e `current` (os valores exibidos no
/// formulário) | Principais métodos: `new`, `current`, `saved`, `apply`, `is_dirty`,
/// `restore_defaults`, `cancel`, `file_name_preview`, `validate` e `mark_saved`.
///
/// Todo o módulo é lógica pura: nada é lido nem gravado em disco e nenhum relógio é consultado. A
/// gravação cabe ao binário, via `config::save_atomic`, do resultado de `validate`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsDraft {
    /// Último valor gravado (ou carregado), usado como base de `is_dirty` e `cancel`.
    saved: AppConfig,
    /// Valores exibidos no formulário, já dentro do domínio dos campos editáveis.
    current: AppConfig,
}

impl SettingsDraft {
    /// Abre um rascunho a partir da configuração gravada, exibindo os valores já corrigidos.
    /// Input: `saved` com a configuração carregada | Output: `SettingsDraft` limpo, com
    /// `current` igual a `saved.clone().sanitized()`.
    ///
    /// Um `saved` inválido (por exemplo, atraso fora de `VALID_DELAY_SECS`) deixa o rascunho novo
    /// já "alterado": gravar de novo corrige o arquivo.
    pub fn new(saved: AppConfig) -> Self {
        let current = saved.clone().sanitized();
        Self { saved, current }
    }

    /// Devolve os valores exibidos no formulário.
    /// Input: nenhum | Output: referência a `AppConfig` com os valores atuais do rascunho.
    pub fn current(&self) -> &AppConfig {
        &self.current
    }

    /// Devolve o último valor gravado (ou carregado), sem sanear.
    /// Input: nenhum | Output: referência a `AppConfig` tal como veio do disco ou da gravação.
    pub fn saved(&self) -> &AppConfig {
        &self.saved
    }

    /// Aplica uma edição de campo sobre os valores exibidos, sem tocar nos demais campos.
    /// Input: `edit` com a alteração escolhida no formulário | Output: efeito colateral em
    /// `current`; nenhum campo fora do formulário (`default_mode`, `history_max_items` etc.) muda.
    ///
    /// Os limites são aplicados aqui: opacidade é limitada a `MAX_OVERLAY_OPACITY`, qualidade JPEG
    /// a `1..=100` e um diretório de caminho vazio vira `None`. O padrão de nome é guardado sem
    /// aparar nem validar; `validate` é quem recusa o que não pode ser gravado.
    pub fn apply(&mut self, edit: SettingsEdit) {
        match edit {
            SettingsEdit::Timing(timing) => self.current.timing = timing,
            SettingsEdit::OverlayOpacity(value) => {
                self.current.overlay_opacity = value.min(MAX_OVERLAY_OPACITY);
            }
            SettingsEdit::AfterCapture(after) => self.current.after_capture = after,
            SettingsEdit::SaveDir(dir) => self.current.save_dir = non_empty_dir(dir),
            SettingsEdit::FileNamePattern(pattern) => self.current.file_name_pattern = pattern,
            SettingsEdit::ImageFormat(format) => self.current.image_format = format,
            SettingsEdit::JpegQuality(quality) => {
                self.current.jpeg_quality = quality.clamp(JPEG_QUALITY_MIN, JPEG_QUALITY_MAX);
            }
            SettingsEdit::Theme(theme) => self.current.theme = theme,
            SettingsEdit::PrivateMode(private) => self.current.private_mode = private,
            SettingsEdit::Notify(notify) => self.current.notify = notify,
            SettingsEdit::Language(language) => self.current.language = language,
        }
    }

    /// Informa se o formulário tem alteração pendente em relação ao último valor gravado.
    /// Input: nenhum | Output: `true` quando `current` difere de `saved`, comparados sem sanear.
    pub fn is_dirty(&self) -> bool {
        self.current != self.saved
    }

    /// Devolve todos os campos do formulário aos padrões, sem gravar nada.
    /// Input: nenhum | Output: efeito colateral: `current` vira `AppConfig::default()`; `saved`
    /// continua o último valor gravado.
    pub fn restore_defaults(&mut self) {
        self.current = AppConfig::default();
    }

    /// Descarta as edições e volta o formulário ao último valor gravado já corrigido.
    /// Input: nenhum | Output: efeito colateral: `current` vira `saved.clone().sanitized()`;
    /// `saved` não muda.
    pub fn cancel(&mut self) {
        self.current = self.saved.clone().sanitized();
    }

    /// Monta o nome de arquivo completo que as capturas teriam agora.
    /// Input: `stamp` com a data e hora já decompostas | Output: `Ok` com o nome e a extensão
    /// atuais ou `Err(FileNameError)` quando o padrão tem marcador desconhecido ou fica vazio.
    ///
    /// A prévia só lê o rascunho: nada é criado em disco e o rascunho não muda.
    pub fn file_name_preview(&self, stamp: &Stamp) -> Result<String, FileNameError> {
        file_name_with_extension(
            &self.current.file_name_pattern,
            stamp,
            self.current.image_format,
        )
    }

    /// Valida o formulário e devolve a configuração pronta para ser gravada.
    /// Input: `stamp` com a data e hora já decompostas | Output: `Ok` com
    /// `current.clone().sanitized()` ou `Err(FileNameError)` do mesmo padrão usado na prévia.
    ///
    /// A validação recusa marcador desconhecido, padrão vazio e padrão que fica vazio depois do
    /// saneamento (como `" . "`). O rascunho não é alterado: quem grava é o binário, com o valor
    /// devolvido e `config::save_atomic`.
    pub fn validate(&self, stamp: &Stamp) -> Result<AppConfig, FileNameError> {
        self.file_name_preview(stamp)?;
        Ok(self.current.clone().sanitized())
    }

    /// Adota a configuração gravada como nova base do rascunho.
    /// Input: `saved` com o valor que acabou de ser gravado | Output: efeito colateral: `saved`
    /// recebe `saved.clone()` e `current` recebe o mesmo valor, deixando o rascunho limpo.
    pub fn mark_saved(&mut self, saved: AppConfig) {
        self.saved = saved.clone();
        self.current = saved;
    }
}

/// Normaliza o diretório de salvamento vindo do formulário.
/// Input: `dir` opcional | Output: `None` para `None` e para um caminho vazio; o resto entra sem
/// mudança.
fn non_empty_dir(dir: Option<PathBuf>) -> Option<PathBuf> {
    match dir {
        Some(path) if path.as_os_str().is_empty() => None,
        other => other,
    }
}

/// Devolve o rótulo em português de uma temporização.
/// Input: `t` com a temporização | Output: texto exibido na lista de temporizações.
pub fn timing_label(t: TimingPreference) -> &'static str {
    match t {
        TimingPreference::Auto => "Automático",
        TimingPreference::Frozen => "Congelar a tela",
        TimingPreference::Live => "Ao vivo (experimental)",
    }
}

/// Devolve o rótulo em português de um destino após a captura.
/// Input: `a` com o destino opcional (`None` é o padrão do ponto de entrada) | Output: texto
/// exibido na lista de destinos.
pub fn after_label(a: Option<AfterCapture>) -> &'static str {
    match a {
        None => "Padrão do ponto de entrada",
        Some(AfterCapture::Edit) => "Abrir no editor",
        Some(AfterCapture::Copy) => "Copiar",
        Some(AfterCapture::CopyEdit) => "Copiar e abrir no editor",
    }
}

/// Devolve o rótulo em português de uma preferência de tema.
/// Input: `t` com a preferência de tema | Output: texto exibido na lista de temas.
pub fn theme_label(t: ThemePreference) -> &'static str {
    match t {
        ThemePreference::System => "Seguir o sistema",
        ThemePreference::Light => "Claro",
        ThemePreference::Dark => "Escuro",
    }
}

/// Devolve o rótulo em português de um formato de imagem.
/// Input: `f` com o formato | Output: `"PNG"` ou `"JPEG"`.
pub fn format_label(f: ImageFormat) -> &'static str {
    match f {
        ImageFormat::Png => "PNG",
        ImageFormat::Jpeg => "JPEG",
    }
}

/// Devolve o texto do atraso padrão exibido no formulário.
/// Input: `secs` com o atraso em segundos | Output: `"Sem atraso"` para `0` e
/// `"{secs} segundos"` para os demais valores.
pub fn delay_label(secs: u8) -> String {
    if secs == 0 {
        DELAY_NONE_LABEL.to_string()
    } else {
        format!("{secs} segundos")
    }
}

/// Converte uma falha do nome de arquivo no texto mostrado ao usuário.
/// Input: `err` com a falha devolvida pela prévia ou pela validação | Output: mensagem em
/// português; para marcador desconhecido, o texto lista os marcadores aceitos.
pub fn describe_file_name_error(err: &FileNameError) -> String {
    match err {
        FileNameError::UnknownToken(token) => {
            format!("{UNKNOWN_TOKEN_PREFIX}{token}{UNKNOWN_TOKEN_SUFFIX}")
        }
        FileNameError::Empty => EMPTY_FILE_NAME_LABEL.to_string(),
    }
}
