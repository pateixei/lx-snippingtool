//! Módulo: `config`
//! Objetivos: Definir o esquema de configuração da aplicação, aplicar os padrões e limites das
//! preferências da Fase 2 (destino de salvamento, nome de arquivo, formato de imagem, qualidade
//! JPEG, tema, modo privado, temporização e preferência de idioma) e garantir leitura e gravação
//! atômica em TOML.
//! Principais itens: `CaptureMode`, `ImageFormat`, `ThemePreference`, `TimingPreference`,
//! `LanguagePreference`,
//! `AppConfig` (com `sanitized`, `export_format` e `overlay_alpha`),
//! `ThemePreference::resolve_dark`, `DEFAULT_FILE_NAME_PATTERN`, `DEFAULT_OVERLAY_OPACITY`,
//! `MAX_OVERLAY_OPACITY`, `VALID_DELAY_SECS`, `is_valid_delay`, `default_notify`, `ConfigError`,
//! `default_config_path`, `load_or_default` e `save_atomic`.
//! Última alteração: 2026-12-21

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::delivery::AfterCapture;
use crate::export::{ExportFormat, DEFAULT_JPEG_QUALITY};
use crate::i18n::LanguagePreference;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

/// Limite padrão de capturas PNG mantidas no histórico local.
pub const DEFAULT_HISTORY_MAX_ITEMS: usize = 50;

/// Padrão inicial do nome de arquivo das capturas salvas.
pub const DEFAULT_FILE_NAME_PATTERN: &str = "Snip_{date}_{time}";

/// Opacidade padrão (em %) do escurecimento do seletor congelado.
pub const DEFAULT_OVERLAY_OPACITY: u8 = 38;

/// Opacidade máxima (em %) aceita para o escurecimento do seletor.
pub const MAX_OVERLAY_OPACITY: u8 = 90;

/// Atrasos aceitos, em segundos.
pub const VALID_DELAY_SECS: [u8; 4] = [0, 3, 5, 10];

/// Indica se `secs` é um atraso aceito (`0`, `3`, `5` ou `10`).
/// Input: `secs` candidato | Output: `true` quando `secs` está em `VALID_DELAY_SECS`.
pub fn is_valid_delay(secs: u8) -> bool {
    VALID_DELAY_SECS.contains(&secs)
}

/// Enumera os modos de captura e gravação suportados pela aplicação.
/// Armazena: variantes `Rect`, `Freeform`, `Window`, `Fullscreen` e `Record` | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum CaptureMode {
    /// Seleção retangular para captura de imagem.
    #[default]
    Rect,
    /// Seleção à mão livre (laço).
    Freeform,
    /// Captura de uma janela individual.
    Window,
    /// Captura de toda a área de trabalho em tela cheia.
    Fullscreen,
    /// Modo de gravação de tela (vídeo e áudio).
    Record,
}

/// Enumera os formatos de imagem suportados para as capturas salvas em disco.
/// Armazena: variantes `Png` (padrão) e `Jpeg` | Principais métodos: `extension` e `to_export`.
/// Serializa em TOML com `rename_all = "kebab-case"` (`png` e `jpeg`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ImageFormat {
    /// PNG sem perdas.
    #[default]
    Png,
    /// JPEG com perda controlada pela qualidade escolhida.
    Jpeg,
}

/// Enumera as preferências de tema visual da interface.
/// Armazena: variantes `System` (padrão), `Light` e `Dark` | Principais métodos: `resolve_dark`.
/// Serializa em TOML com `rename_all = "kebab-case"` (`system`, `light` e `dark`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ThemePreference {
    /// Seguir o tema do ambiente de desktop.
    #[default]
    System,
    /// Forçar o tema claro.
    Light,
    /// Forçar o tema escuro.
    Dark,
}

impl ThemePreference {
    /// Decide se a interface usa tema escuro.
    /// Input: `self` (a preferência) e `system_dark` (tema detectado no sistema) | Output:
    /// `true` para escuro; `System` devolve `system_dark`, `Light` devolve `false` e `Dark`
    /// devolve `true`.
    pub fn resolve_dark(self, system_dark: bool) -> bool {
        match self {
            ThemePreference::System => system_dark,
            ThemePreference::Light => false,
            ThemePreference::Dark => true,
        }
    }
}

/// Enumera as preferências de temporização da captura.
/// Armazena: variantes `Auto` (padrão), `Frozen` e `Live` | Principais métodos: nenhum (tipo de dados).
/// Serializa em TOML com `rename_all = "kebab-case"` (`auto`, `frozen` e `live`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum TimingPreference {
    /// Decidir automaticamente conforme o conteúdo da tela.
    #[default]
    Auto,
    /// Congelar a imagem exibida durante a seleção.
    Frozen,
    /// Manter a captura ao vivo durante a seleção.
    Live,
}

impl ImageFormat {
    /// Devolve a extensão de arquivo sem ponto para o formato escolhido.
    /// Input: `self` (o formato) | Output: `"png"` para `Png` e `"jpg"` para `Jpeg`.
    pub fn extension(self) -> &'static str {
        match self {
            ImageFormat::Png => "png",
            ImageFormat::Jpeg => "jpg",
        }
    }

    /// Converte a preferência de formato no contrato de exportação de imagens.
    /// Input: `self` (o formato) e `jpeg_quality` bruta | Output: `ExportFormat::Png` ou
    /// `ExportFormat::Jpeg` com a qualidade limitada a `1..=100`.
    pub fn to_export(self, jpeg_quality: u8) -> ExportFormat {
        match self {
            ImageFormat::Png => ExportFormat::Png,
            ImageFormat::Jpeg => ExportFormat::Jpeg {
                quality: jpeg_quality.clamp(1, 100),
            },
        }
    }
}

impl From<TimingPreference> for crate::capture::CaptureTiming {
    /// Converte a preferência de temporização persistida no contrato de captura.
    /// Input: `value` (a preferência) | Output: `CaptureTiming` correspondente.
    fn from(value: TimingPreference) -> Self {
        match value {
            TimingPreference::Auto => crate::capture::CaptureTiming::Auto,
            TimingPreference::Frozen => crate::capture::CaptureTiming::Frozen,
            TimingPreference::Live => crate::capture::CaptureTiming::Live,
        }
    }
}

/// Representa a configuração persistente do usuário armazenada em `config.toml`.
/// Armazena: `default_mode`, `default_delay_secs`, `auto_copy`, `save_original_to_history`,
/// `history_max_items`, `after_capture`, `notify`, `save_dir`, `file_name_pattern`,
/// `image_format`, `jpeg_quality`, `theme`, `private_mode`, `timing`, `overlay_opacity` e
/// `language` | Principais métodos: `Default::default`, `sanitized`, `export_format` e
/// `overlay_alpha`.
///
/// Arquivos antigos, escritos antes das chaves `after_capture`, `notify`, das preferências da
/// Fase 2, de `overlay_opacity` e de `language`, continuam carregando com os padrões dos campos
/// ausentes, sem alterar as demais preferências já gravadas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// Modo padrão usado quando o app abre sem `--mode`.
    pub default_mode: CaptureMode,
    /// Atraso padrão em segundos antes da captura (`0`, `3`, `5` ou `10`).
    pub default_delay_secs: u8,
    /// Define se a imagem capturada original é copiada automaticamente para a área de transferência ao abrir o editor.
    pub auto_copy: bool,
    /// Define se a captura original não editada é salva automaticamente no histórico local antes da edição.
    pub save_original_to_history: bool,
    /// Quantidade máxima de arquivos PNG mantidos no histórico local.
    ///
    /// Com `0`, `SnipStore::prune` apaga todas as entradas, inclusive a recém salva por
    /// `save_png`, ou seja, o histórico fica efetivamente vazio; `sanitized` mantém o valor
    /// informado, sem corrigi-lo.
    pub history_max_items: usize,
    /// Destino preferido após a captura; `None` mantém o comportamento do ponto de entrada.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_capture: Option<AfterCapture>,
    /// Notificar após copiar; ausente em arquivos antigos significa `true`.
    #[serde(default = "default_notify")]
    pub notify: bool,
    /// Diretório onde as capturas são gravadas; `None` mantém o destino padrão da plataforma.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub save_dir: Option<PathBuf>,
    /// Padrão do nome de arquivo das capturas salvas, com tokens entre chaves.
    pub file_name_pattern: String,
    /// Formato de imagem usado ao salvar as capturas.
    pub image_format: ImageFormat,
    /// Qualidade JPEG escolhida (`1..=100`), usada apenas quando `image_format` é `Jpeg`.
    pub jpeg_quality: u8,
    /// Preferência de tema visual da interface.
    pub theme: ThemePreference,
    /// Modo privado: bloqueia qualquer persistência local da captura.
    pub private_mode: bool,
    /// Preferência de temporização da captura.
    pub timing: TimingPreference,
    /// Opacidade do escurecimento do seletor congelado, em porcentagem (`0..=MAX_OVERLAY_OPACITY`).
    pub overlay_opacity: u8,
    /// Idioma da interface; `Auto` (padrão, também para arquivos antigos) segue o sistema.
    pub language: LanguagePreference,
}

/// Valor padrão de `AppConfig::notify`, preservando o comportamento atual de notificar após copiar.
/// Input: nenhum | Output: `true`.
fn default_notify() -> bool {
    true
}

impl Default for AppConfig {
    /// Constrói a configuração padrão inicial da aplicação.
    /// Input: nenhum | Output: instância padrão de `AppConfig`.
    fn default() -> Self {
        Self {
            default_mode: CaptureMode::Rect,
            default_delay_secs: 0,
            auto_copy: false,
            save_original_to_history: false,
            history_max_items: DEFAULT_HISTORY_MAX_ITEMS,
            after_capture: None,
            notify: default_notify(),
            save_dir: None,
            file_name_pattern: DEFAULT_FILE_NAME_PATTERN.to_string(),
            image_format: ImageFormat::Png,
            jpeg_quality: DEFAULT_JPEG_QUALITY,
            theme: ThemePreference::System,
            private_mode: false,
            timing: TimingPreference::Auto,
            overlay_opacity: DEFAULT_OVERLAY_OPACITY,
            language: LanguagePreference::Auto,
        }
    }
}

impl AppConfig {
    /// Corrige valores fora do domínio sem alterar os demais campos da configuração.
    /// Input: `self` (a configuração possivelmente inconsistente) | Output: `AppConfig` saneado.
    ///
    /// Regras: atraso inválido vira `0`; `jpeg_quality` é limitada a `1..=100`; um padrão de nome
    /// vazio volta para `DEFAULT_FILE_NAME_PATTERN` (padrões não vazios são mantidos exatamente
    /// como estão); `save_dir` vazio vira `None`; `overlay_opacity` é limitada a
    /// `MAX_OVERLAY_OPACITY`; `history_max_items` nunca muda.
    pub fn sanitized(self) -> AppConfig {
        let mut clean = self;
        if !is_valid_delay(clean.default_delay_secs) {
            clean.default_delay_secs = 0;
        }
        clean.jpeg_quality = clean.jpeg_quality.clamp(1, 100);
        if clean.file_name_pattern.trim().is_empty() {
            clean.file_name_pattern = DEFAULT_FILE_NAME_PATTERN.to_string();
        }
        if clean
            .save_dir
            .as_ref()
            .is_some_and(|dir| dir.as_os_str().is_empty())
        {
            clean.save_dir = None;
        }
        clean.overlay_opacity = clean.overlay_opacity.min(MAX_OVERLAY_OPACITY);
        clean
    }

    /// Devolve o contrato de exportação correspondente às preferências de formato e qualidade.
    /// Input: `self` (as preferências) | Output: `ExportFormat` com a qualidade já limitada.
    pub fn export_format(&self) -> ExportFormat {
        self.image_format.to_export(self.jpeg_quality)
    }

    /// Converte a opacidade em alfa (`0.0..=0.9`), já limitada ao teto.
    /// Input: `&self` (a configuração) | Output: `f32` =
    /// `min(overlay_opacity, MAX_OVERLAY_OPACITY) / 100`.
    pub fn overlay_alpha(&self) -> f32 {
        f32::from(self.overlay_opacity.min(MAX_OVERLAY_OPACITY)) / 100.0
    }
}

/// Enumera as falhas possíveis ao localizar, ler, validar ou salvar `AppConfig`.
/// Armazena: variantes `NoConfigDir`, `Io`, `Parse` e `Serialize` | Principais métodos: `Display`, `Error`.
#[derive(Debug, Error)]
pub enum ConfigError {
    /// Falha ao resolver o diretório de configuração XDG.
    #[error("unable to determine XDG configuration directory")]
    NoConfigDir,
    /// Erro de entrada/saída ao acessar o arquivo de configuração.
    #[error("config I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// Erro ao interpretar o arquivo TOML.
    #[error("failed to parse config TOML: {0}")]
    Parse(#[from] toml::de::Error),
    /// Erro ao serializar a estrutura em TOML.
    #[error("failed to serialize config TOML: {0}")]
    Serialize(#[from] toml::ser::Error),
}

/// Resolve o caminho padrão do arquivo de configuração XDG da aplicação.
/// Input: nenhum | Output: `Result<PathBuf, ConfigError>` apontando para `config.toml`.
pub fn default_config_path() -> Result<PathBuf, ConfigError> {
    let dirs = ProjectDirs::from("io.github", "lx_snippingtool", "lx-snippingtool")
        .ok_or(ConfigError::NoConfigDir)?;
    Ok(dirs.config_dir().join("config.toml"))
}

/// Carrega a configuração do caminho XDG padrão ou devolve os valores padrão se ausente.
/// Input: nenhum | Output: `Result<AppConfig, ConfigError>` com a configuração carregada.
pub fn load_or_default() -> Result<AppConfig, ConfigError> {
    let path = default_config_path()?;
    load_or_default_from(&path)
}

/// Lê `AppConfig` de um caminho específico, retornando `AppConfig::default()` se o arquivo não existir.
/// Input: `path` do arquivo TOML | Output: `Result<AppConfig, ConfigError>` carregado ou padrão.
pub fn load_or_default_from(path: &Path) -> Result<AppConfig, ConfigError> {
    match fs::read_to_string(path) {
        Ok(contents) => Ok(toml::from_str(&contents)?),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(AppConfig::default()),
        Err(err) => Err(ConfigError::Io(err)),
    }
}

/// Salva `AppConfig` de forma atômica no caminho XDG padrão.
/// Input: referência a `AppConfig` | Output: `Result<(), ConfigError>` indicando sucesso ou erro.
pub fn save_atomic(config: &AppConfig) -> Result<(), ConfigError> {
    let path = default_config_path()?;
    save_atomic_to(config, &path)
}

/// Escreve `AppConfig` de forma atômica em `path` usando arquivo temporário e `rename`.
/// Input: referência a `AppConfig` e `path` de destino | Output: `Result<(), ConfigError>` da operação.
pub fn save_atomic_to(config: &AppConfig, path: &Path) -> Result<(), ConfigError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let serialized = toml::to_string_pretty(config)?;
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let tmp_name = format!(
        ".{}.tmp.{}",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("config.toml"),
        Uuid::new_v4()
    );
    let tmp_path = parent.join(tmp_name);

    let write_res = (|| -> std::io::Result<()> {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        file.write_all(serialized.as_bytes())?;
        file.sync_all()?;
        fs::rename(&tmp_path, path)?;
        Ok(())
    })();

    if write_res.is_err() {
        let _ = fs::remove_file(&tmp_path);
    }

    write_res.map_err(ConfigError::Io)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("lx_snip_cfg_test_{}_{}", Uuid::new_v4(), name))
    }

    #[test]
    fn defaults_match_spec() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.default_mode, CaptureMode::Rect);
        assert_eq!(cfg.default_delay_secs, 0);
        assert!(!cfg.auto_copy);
        assert!(!cfg.save_original_to_history);
        assert_eq!(cfg.history_max_items, 50);
        assert_eq!(cfg.after_capture, None);
        assert!(cfg.notify);
    }

    #[test]
    fn missing_file_returns_default() {
        let path = temp_path("missing.toml");
        let cfg = load_or_default_from(&path).expect("missing file should return default");
        assert_eq!(cfg, AppConfig::default());
    }

    #[test]
    fn partial_toml_fills_defaults() {
        let path = temp_path("partial.toml");
        fs::write(
            &path,
            "default_mode = \"freeform\"\ndefault_delay_secs = 5\n",
        )
        .unwrap();
        let cfg = load_or_default_from(&path).unwrap();
        let _ = fs::remove_file(&path);

        assert_eq!(cfg.default_mode, CaptureMode::Freeform);
        assert_eq!(cfg.default_delay_secs, 5);
        assert!(!cfg.auto_copy);
        assert!(!cfg.save_original_to_history);
        assert_eq!(cfg.history_max_items, 50);
        assert_eq!(cfg.after_capture, None);
        assert!(cfg.notify);
    }

    #[test]
    fn existing_config_migration_preserves_auto_copy_and_keeps_original_history_off() {
        let path = temp_path("legacy.toml");
        fs::write(&path, "auto_copy = true\nhistory_max_items = 30\n").unwrap();
        let cfg = load_or_default_from(&path).unwrap();
        let _ = fs::remove_file(&path);

        assert!(cfg.auto_copy);
        assert!(!cfg.save_original_to_history);
        assert_eq!(cfg.history_max_items, 30);
        assert_eq!(cfg.after_capture, None);
        assert!(cfg.notify);
    }

    #[test]
    fn save_atomic_round_trip() {
        let dir = temp_path("dir");
        let path = dir.join("config.toml");
        let cfg = AppConfig {
            default_mode: CaptureMode::Window,
            default_delay_secs: 10,
            auto_copy: true,
            save_original_to_history: true,
            history_max_items: 25,
            after_capture: Some(AfterCapture::CopyEdit),
            notify: false,
            save_dir: Some(PathBuf::from("/tmp/lx-snips")),
            file_name_pattern: "Tela {date}".to_string(),
            image_format: ImageFormat::Jpeg,
            jpeg_quality: 70,
            theme: ThemePreference::Dark,
            private_mode: true,
            timing: TimingPreference::Live,
            overlay_opacity: 42,
            language: LanguagePreference::PtBr,
        };

        save_atomic_to(&cfg, &path).unwrap();
        let written = fs::read_to_string(&path).unwrap();
        let loaded = load_or_default_from(&path).unwrap();
        let _ = fs::remove_dir_all(&dir);

        assert_eq!(loaded, cfg);
        assert!(written.contains("after_capture = \"copy-edit\""));
        assert!(written.contains("notify = false"));
        assert!(written.contains("file_name_pattern = \"Tela {date}\""));
        assert!(written.contains("image_format = \"jpeg\""));
        assert!(written.contains("jpeg_quality = 70"));
        assert!(written.contains("theme = \"dark\""));
        assert!(written.contains("private_mode = true"));
        assert!(written.contains("timing = \"live\""));
        assert!(written.contains("overlay_opacity = 42"));
    }

    #[test]
    fn legacy_file_fills_the_phase_two_defaults() {
        let path = temp_path("legacy-phase-two.toml");
        fs::write(
            &path,
            "default_mode = \"window\"\ndefault_delay_secs = 5\nnotify = false\n",
        )
        .unwrap();
        let cfg = load_or_default_from(&path).unwrap();
        let _ = fs::remove_file(&path);

        assert_eq!(cfg.default_mode, CaptureMode::Window);
        assert_eq!(cfg.default_delay_secs, 5);
        assert!(!cfg.notify);
        assert_eq!(
            cfg,
            AppConfig {
                default_mode: CaptureMode::Window,
                default_delay_secs: 5,
                notify: false,
                ..AppConfig::default()
            }
        );
    }

    #[test]
    fn saving_the_default_omits_save_dir() {
        let path = temp_path("save-dir-omitted.toml");
        save_atomic_to(&AppConfig::default(), &path).unwrap();
        let written = fs::read_to_string(&path).unwrap();
        let loaded = load_or_default_from(&path).unwrap();
        let _ = fs::remove_file(&path);

        assert!(!written.contains("save_dir"), "{written}");
        assert!(written.contains("file_name_pattern = \"Snip_{date}_{time}\""));
        assert!(written.contains("image_format = \"png\""));
        assert!(written.contains("jpeg_quality = 90"));
        assert!(written.contains("theme = \"system\""));
        assert!(written.contains("private_mode = false"));
        assert!(written.contains("timing = \"auto\""));
        assert_eq!(loaded, AppConfig::default());
    }

    #[test]
    fn sanitized_fixes_only_the_fields_outside_the_domain() {
        let cfg = AppConfig {
            default_mode: CaptureMode::Record,
            default_delay_secs: 7,
            auto_copy: true,
            save_original_to_history: true,
            history_max_items: 0,
            after_capture: Some(AfterCapture::Edit),
            notify: false,
            save_dir: Some(PathBuf::new()),
            file_name_pattern: "   ".to_string(),
            image_format: ImageFormat::Jpeg,
            jpeg_quality: 200,
            theme: ThemePreference::Light,
            private_mode: true,
            timing: TimingPreference::Frozen,
            overlay_opacity: 120,
            language: LanguagePreference::En,
        };
        let clean = cfg.sanitized();

        assert_eq!(clean.default_delay_secs, 0);
        assert_eq!(clean.jpeg_quality, 100);
        assert_eq!(clean.file_name_pattern, DEFAULT_FILE_NAME_PATTERN);
        assert_eq!(clean.save_dir, None);
        assert_eq!(clean.history_max_items, 0);
        assert_eq!(clean.default_mode, CaptureMode::Record);
        assert!(clean.auto_copy);
        assert!(clean.save_original_to_history);
        assert_eq!(clean.after_capture, Some(AfterCapture::Edit));
        assert!(!clean.notify);
        assert_eq!(clean.image_format, ImageFormat::Jpeg);
        assert_eq!(clean.theme, ThemePreference::Light);
        assert!(clean.private_mode);
        assert_eq!(clean.timing, TimingPreference::Frozen);
        assert_eq!(clean.overlay_opacity, MAX_OVERLAY_OPACITY);
        assert_eq!(clean.clone().sanitized(), clean);
    }

    #[test]
    fn export_format_follows_image_format_and_quality() {
        let png = AppConfig::default();
        assert_eq!(png.export_format(), crate::export::ExportFormat::Png);

        let jpeg = AppConfig {
            image_format: ImageFormat::Jpeg,
            jpeg_quality: 0,
            ..AppConfig::default()
        };
        assert_eq!(
            jpeg.export_format(),
            crate::export::ExportFormat::Jpeg { quality: 1 }
        );
    }

    #[test]
    fn default_destination_key_is_omitted_when_saved() {
        let path = temp_path("defaults.toml");
        save_atomic_to(&AppConfig::default(), &path).unwrap();
        let written = fs::read_to_string(&path).unwrap();
        let loaded = load_or_default_from(&path).unwrap();
        let _ = fs::remove_file(&path);

        assert!(!written.contains("after_capture"));
        assert!(written.contains("notify = true"));
        assert_eq!(loaded, AppConfig::default());
    }

    #[test]
    fn invalid_toml_returns_parse_error() {
        let path = temp_path("invalid.toml");
        fs::write(&path, "default_mode = [invalid").unwrap();
        let err = load_or_default_from(&path).unwrap_err();
        let _ = fs::remove_file(&path);

        assert!(matches!(err, ConfigError::Parse(_)));
    }
}
