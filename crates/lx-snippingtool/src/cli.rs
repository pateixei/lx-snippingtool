//! Módulo: `cli`
//! Objetivos: Definir os argumentos de linha de comando do binário `lx-snippingtool` com `clap`,
//! validar os conflitos entre as flags e converter cada pedido na linha de comando no contrato puro
//! do núcleo (`LaunchArgs`), sem qualquer E/S nem decisão de interface. O objetivo inclui a
//! abertura direta dos Ajustes por `--settings` e de um arquivo PNG ou JPEG posicional por
//! `FILE`, usado pelo desktop "Abrir com".
//! Principais itens: `Cli`, `CliMode`, `CliAfter`, `CliTiming`, `Cli::launch_args` e as conversões
//! `From<CliMode> for CaptureMode`, `From<CliAfter> for AfterCapture`,
//! `From<CliTiming> for CaptureTiming` e `From<CliTiming> for TimingPreference`. A instalação e a
//! remoção do atalho global são expostas por `--install-shortcut` e `--uninstall-shortcut`;
//! a instalação e a remoção do lançador e ícone do usuário são expostas por
//! `--install-desktop` e `--uninstall-desktop`.
//! Última alteração: 2026-12-21

use std::path::PathBuf;

use clap::{Parser, ValueEnum};
use lx_snip_core::capture::CaptureTiming;
use lx_snip_core::config::{CaptureMode, TimingPreference};
use lx_snip_core::delivery::AfterCapture;
use lx_snip_core::launch::LaunchArgs;

/// Opções de modo de captura aceitas via argumento `--mode` da linha de comando.
/// Armazena: variantes `Rect`, `Freeform`, `Window`, `Full` e `Record` |
/// Principais métodos: `From<CliMode> for CaptureMode`.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CliMode {
    /// Seleção retangular.
    Rect,
    /// Seleção de área livre.
    Freeform,
    /// Seleção de janela.
    Window,
    /// Captura da tela inteira.
    Full,
    /// Gravação de vídeo.
    Record,
}

impl From<CliMode> for CaptureMode {
    /// Converte o modo informado na linha de comando (`CliMode`) para o `CaptureMode` interno.
    /// Input: `value` (`CliMode`) | Output: variante correspondente de `CaptureMode`.
    fn from(value: CliMode) -> Self {
        match value {
            CliMode::Rect => CaptureMode::Rect,
            CliMode::Freeform => CaptureMode::Freeform,
            CliMode::Window => CaptureMode::Window,
            CliMode::Full => CaptureMode::Fullscreen,
            CliMode::Record => CaptureMode::Record,
        }
    }
}

/// Destino explícito da captura aceito na linha de comando.
/// Armazena: variantes `Copy`, `Edit` e `CopyEdit` | Principais métodos: conversão para `AfterCapture`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CliAfter {
    /// Copia e encerra.
    Copy,
    /// Abre o editor.
    Edit,
    /// Copia e abre o editor.
    CopyEdit,
}

impl From<CliAfter> for AfterCapture {
    /// Converte a opção da linha de comando no contrato do núcleo.
    /// Input: `CliAfter` | Output: `AfterCapture`.
    fn from(value: CliAfter) -> Self {
        match value {
            CliAfter::Copy => AfterCapture::Copy,
            CliAfter::Edit => AfterCapture::Edit,
            CliAfter::CopyEdit => AfterCapture::CopyEdit,
        }
    }
}

/// Momento da captura aceito na linha de comando.
/// Armazena: variantes `Auto`, `Live` e `Frozen` |
/// Principais métodos: conversão para `CaptureTiming` e para `TimingPreference`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CliTiming {
    /// Ao vivo só onde já validado; hoje sempre congelado.
    Auto,
    /// Pede a seleção ao vivo.
    Live,
    /// Congela a imagem antes da seleção.
    Frozen,
}

impl From<CliTiming> for CaptureTiming {
    /// Converte a opção da linha de comando no contrato do núcleo.
    /// Input: `CliTiming` | Output: `CaptureTiming`.
    fn from(value: CliTiming) -> Self {
        match value {
            CliTiming::Auto => CaptureTiming::Auto,
            CliTiming::Live => CaptureTiming::Live,
            CliTiming::Frozen => CaptureTiming::Frozen,
        }
    }
}

impl From<CliTiming> for TimingPreference {
    /// Converte a opção da linha de comando na preferência de temporização salva em disco.
    /// Input: `value` (`CliTiming`) | Output: `TimingPreference` correspondente.
    fn from(value: CliTiming) -> Self {
        match value {
            CliTiming::Auto => TimingPreference::Auto,
            CliTiming::Live => TimingPreference::Live,
            CliTiming::Frozen => TimingPreference::Frozen,
        }
    }
}

/// Argumentos de linha de comando suportados pelo executável `lx-snippingtool`.
/// Armazena: `mode`, `delay`, `editor`, `history`, `tray`, `install_shortcut`, `uninstall_shortcut`,
/// `install_desktop`, `uninstall_desktop`, `hold_clipboard`,
/// `hold_notify`, `hold_offer_edit`, `prototype_live`, `timing`, `private`, `home`, `quick`,
/// `after`, `settings` e `file` | Principais métodos: `Parser::parse` (derivado via `clap`) e `launch_args`.
#[derive(Debug, Parser)]
#[command(
    name = "lx-snippingtool",
    version,
    about = "Windows 11 Snipping Tool clone for Linux desktops"
)]
pub struct Cli {
    /// Capture mode: rect, freeform, window, or full.
    #[arg(long, value_enum)]
    pub mode: Option<CliMode>,

    /// Atraso antes da captura: 0, 3, 5 ou 10 segundos.
    #[arg(long, value_parser = lx_snip_core::launch::parse_delay_arg)]
    pub delay: Option<u8>,

    /// Open an existing PNG file directly in the annotation editor.
    #[arg(long, value_name = "PATH")]
    pub editor: Option<PathBuf>,

    /// Open the local Snip History browser.
    #[arg(long)]
    pub history: bool,

    /// Register an optional StatusNotifierItem (`ksni`) system tray icon.
    #[arg(long)]
    pub tray: bool,

    /// Register Ctrl+Shift+S global shortcut (gsettings on GNOME, Windows Run tray startup on Windows) and exit.
    #[arg(long, conflicts_with = "uninstall_shortcut")]
    pub install_shortcut: bool,

    /// Remove the global shortcut registered by --install-shortcut (GNOME) and exit.
    #[arg(long)]
    pub uninstall_shortcut: bool,

    /// Install the launcher (.desktop with "Open With" for PNG/JPEG) and icon for this user, then exit.
    #[arg(long, conflicts_with = "uninstall_desktop")]
    pub install_desktop: bool,

    /// Remove the launcher and icon installed by --install-desktop, then exit.
    #[arg(long)]
    pub uninstall_desktop: bool,

    /// Internal: own the clipboard for a PNG read from stdin until it is replaced.
    #[arg(long, hide = true)]
    pub hold_clipboard: bool,

    /// Internal: history file offered by the holder notification.
    #[arg(long, hide = true, requires = "hold_clipboard")]
    pub hold_notify: Option<PathBuf>,

    /// Internal: offer editing from memory in the holder notification.
    #[arg(long, hide = true, requires = "hold_clipboard")]
    pub hold_offer_edit: bool,

    /// Run the experimental live-selection prototype on Wayland and exit.
    #[arg(long, hide = true)]
    pub prototype_live: bool,

    /// When to take the pixels: auto, frozen, or live (experimental, GNOME Wayland, rect only).
    #[arg(long, value_enum, conflicts_with_all = ["editor", "history"])]
    pub timing: Option<CliTiming>,

    /// Modo privado: não grava a captura no histórico nem mostra recentes.
    #[arg(long)]
    pub private: bool,

    /// Abre a tela inicial (Novo, Gravar, Abrir, Colar, recentes, histórico e ajustes).
    #[arg(long, conflicts_with_all = ["editor", "history", "mode", "delay", "timing", "quick", "after"])]
    pub home: bool,

    /// Quick capture: copy the image and do not open the editor.
    #[arg(long, conflicts_with_all = ["editor", "history"])]
    pub quick: bool,

    /// What to do with the captured image (overrides --quick and preferences).
    #[arg(long, value_enum, conflicts_with_all = ["editor", "history"])]
    pub after: Option<CliAfter>,

    /// Abre os Ajustes: a tela inicial com o painel de preferências já aberto.
    #[arg(long, conflicts_with_all = ["editor", "history", "mode", "delay", "timing", "quick", "after"])]
    pub settings: bool,

    /// PNG or JPEG file to open in the editor (used by "Open With" through `%f`).
    #[arg(value_name = "FILE")]
    pub file: Option<PathBuf>,
}

impl Cli {
    /// Converte as flags de lançamento no contrato puro do núcleo.
    /// Input: `&self` | Output: `LaunchArgs` (flags de bandeja, atalho e internas ficam de fora).
    pub fn launch_args(&self) -> LaunchArgs {
        LaunchArgs {
            mode: self.mode.map(CaptureMode::from),
            delay_secs: self.delay,
            timing: self.timing.map(TimingPreference::from),
            after: self.after.map(AfterCapture::from),
            quick: self.quick,
            private: self.private,
            home: self.home,
            history: self.history,
            editor: self.editor.clone(),
            settings: self.settings,
            open_file: self.file.clone(),
        }
    }
}

#[cfg(test)]
#[path = "tests/cli_acceptance.rs"]
mod cli_acceptance;

#[cfg(test)]
#[path = "tests/cli_settings_acceptance.rs"]
mod cli_settings_acceptance;
