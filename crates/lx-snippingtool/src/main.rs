//! Módulo: `main`
//! Objetivos: Ponto de entrada do binário `lx-snippingtool`, incluindo a abertura direta dos Ajustes (`--settings`),
//! gerenciando parsing de CLI, trava de instância única, despacho entre runners (`iced::daemon` no X11/GNOME/Windows e `iced_layershell` no KDE/wlroots), integração opcional com GTK4/Libadwaita no Linux, bandeja/atalho global (`--tray`), abertura de pasta salva execução dos efeitos do coordenador de captura congelada e manutenção de clipboard/notificação pós-saída.
//! Principais itens: o módulo `cli` (argumentos de linha de comando), `delivery_plan`, `editor_from_reader`, `editor_from_file`, `resolve_live`, `FrozenFrame`, `try_capture_lock`, `spawn_capture`, `run_desktop_command`, `ICON_SVG`, `AppPhase`, `AppMessage`, `AppCore`, `IcedApp`, `LayerShellApp` (Linux), `open_settings_process`, `open_file_in_new_editor`, `open_saved_folder` e `main`
//! As janelas Iced escutam `Ctrl+O`, `Ctrl+V` e arquivos soltos, encaminhando as ações ao estado ou
//! abrindo outro processo do editor sem perder a imagem e as anotações atuais.
//! O módulo `shortcut_setup` executa a instalação e a remoção seguras do atalho global no Linux.
//! Última alteração: 2026-12-21

#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

#[cfg(target_os = "linux")]
mod capture_live;
#[cfg(target_os = "linux")]
mod capture_wayland;
#[cfg(target_os = "windows")]
mod capture_windows;
#[cfg(target_os = "linux")]
mod capture_x11;
mod cli;
mod clipboard;
mod editor;
mod history_view;
#[cfg(target_os = "linux")]
mod holder;
mod home_view;
mod icons;
mod image_sources;
#[cfg(target_os = "linux")]
mod live_bar;
#[cfg(target_os = "linux")]
mod local_clock;
mod native_ui;
mod notification;
mod overlay;
mod recorder;
mod save_dialog;
#[cfg(target_os = "linux")]
mod shortcut_setup;
mod tray;

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
#[cfg(target_os = "linux")]
use std::os::fd::AsFd;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
#[cfg(not(target_os = "linux"))]
use std::sync::Mutex;
use std::time::Duration;

use clap::Parser;
use iced::keyboard;
use iced::widget::{button, container, row, text, Column};
use iced::{Alignment, Element, Length, Size, Subscription, Task};
#[cfg(target_os = "linux")]
use iced_layershell::reexport::{Anchor, KeyboardInteractivity, Layer};
#[cfg(target_os = "linux")]
use iced_layershell::settings::LayerShellSettings;
#[cfg(target_os = "linux")]
use iced_layershell::{to_layer_message, WindowInfoMarker};
use lx_snip_core::capture::{
    AttemptId, CaptureFailure, CaptureTiming, EffectiveTiming, LiveSupport, Selection,
};
use lx_snip_core::config::{load_or_default, AppConfig, CaptureMode, TimingPreference};
use lx_snip_core::delivery::{resolve, AfterCapture, DeliveryPlan, DeliveryRequest, EntryPoint};
use lx_snip_core::export::{encode_rgba, render_and_export, ExportFormat};
use lx_snip_core::flow::{CaptureCoordinator, CaptureEffect, CaptureEvent, CaptureRequest};
use lx_snip_core::home::{recent_items_in, HomeMessage, MAX_RECENTS};
use lx_snip_core::i18n::{system_language, text as i18n_text, Msg};
use lx_snip_core::import::{decode_image, has_supported_extension, ImportError, MAX_IMPORT_BYTES};
use lx_snip_core::launch::{editor_command_args, plan_launch, settings_command_args, LaunchIntent};
use lx_snip_core::platform::{CaptureBackend, CapturedImage, OutputGeometry, WindowBounds};
use lx_snip_core::scene::Point;
use lx_snip_core::settings::{resolve_launch, EntryDefaults, LaunchOverrides};
use lx_snip_core::storage::SnipStore;
use lx_snip_core::telemetry::init_telemetry;
use tracing::{error, info, warn};

#[cfg(target_os = "linux")]
use crate::capture_wayland::{
    capture_desktop_with_binding, capture_window_session, open_window_session,
    PortalCaptureBackend, WaylandScreencastSession, WaylandSourceBinding,
};
#[cfg(target_os = "linux")]
use crate::capture_x11::{list_x11_windows, X11CaptureBackend};
#[cfg(not(target_os = "linux"))]
type WaylandSourceBinding = ();
#[cfg(target_os = "windows")]
use crate::capture_windows::{list_windows, WindowsCaptureBackend};
use crate::cli::Cli;
#[cfg(not(target_os = "linux"))]
use crate::clipboard::AutoClipboardBackend;
use crate::editor::{pick_color_via_system, EditorAction, EditorMessage, EditorState, UiTheme};
use crate::history_view::{HistoryAction, HistoryMessage, HistoryState};
use crate::home_view::{HomeEffect, HomeScreen, HomeViewMessage};
use crate::overlay::{OverlayMessage, OverlayOutcome, OverlayState};
use crate::recorder::{ActiveRecording, PreparedRecording};
use crate::tray::{RecordingTrayHandle, TrayRecordingCmd};
#[cfg(not(target_os = "linux"))]
use lx_snip_core::platform::ClipboardBackend;

/// Resolve o destino da captura a partir da linha de comando e das preferências.
/// Input: origem, escolha explícita, `AppConfig` e modo privado | Output: `DeliveryPlan`.
fn delivery_plan(
    origin: EntryPoint,
    after: Option<AfterCapture>,
    config: &AppConfig,
    private: bool,
) -> DeliveryPlan {
    // Ordem: linha de comando, ponto de entrada e só então a preferência salva.
    let preferred = config
        .after_capture
        .filter(|_| origin == EntryPoint::Window);
    resolve(DeliveryRequest {
        origin,
        after: after.or(preferred),
        auto_copy: config.auto_copy,
        history: config.save_original_to_history,
        private,
        ..DeliveryRequest::default()
    })
}

/// Abre o editor a partir de um PNG recebido por um leitor, sem arquivo intermediário.
/// Input: `reader` com os bytes do PNG | Output: `EditorState` ou mensagem de erro.
fn editor_from_reader(mut reader: impl std::io::Read) -> Result<EditorState, String> {
    let mut bytes = Vec::new();
    reader
        .read_to_end(&mut bytes)
        .map_err(|e| format!("failed to read image: {e}"))?;
    let image = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
        .map_err(|e| format!("failed to decode image: {e}"))?
        .to_rgba8();
    let (width, height) = image.dimensions();
    Ok(EditorState::new(image.into_raw(), width, height))
}

/// Abre o editor a partir de um arquivo PNG ou JPEG, com os limites de `import::decode_image`.
/// Input: `path` do arquivo | Output: `EditorState` ou a mensagem de erro com o caminho; outros
/// formatos (GIF, BMP, WebP etc.) são recusados mesmo quando a crate `image` os decodificaria.
fn editor_from_file(path: &std::path::Path) -> Result<EditorState, String> {
    let fail = |reason: String| format!("failed to open {}: {reason}", path.display());
    let meta = std::fs::metadata(path).map_err(|e| fail(e.to_string()))?;
    if meta.len() > MAX_IMPORT_BYTES as u64 {
        return Err(fail(
            ImportError::TooManyBytes(MAX_IMPORT_BYTES).to_string(),
        ));
    }
    let bytes = std::fs::read(path).map_err(|e| fail(e.to_string()))?;
    let image = decode_image(&bytes).map_err(|e| fail(e.to_string()))?;
    Ok(EditorState::new(image.rgba, image.width, image.height))
}

/// Decide se a captura será ao vivo, sem nunca trocar de modo em silêncio.
/// Input: opção, sessão Wayland, nome do desktop, modo e atraso | Output: `Ok(true)` para ao vivo,
/// `Ok(false)` para congelado ou a explicação de por que o pedido ao vivo não pode ser atendido.
fn resolve_live(
    timing: TimingPreference,
    is_wayland: bool,
    desktop: &str,
    mode: CaptureMode,
    delay_secs: u8,
) -> Result<bool, String> {
    let support = LiveSupport {
        supported: is_wayland
            && desktop.to_ascii_uppercase().contains("GNOME")
            && mode == CaptureMode::Rect
            && delay_secs == 0,
        validated: false,
    };
    let decision = CaptureTiming::from(timing).decide(support);
    if decision.needs_consent {
        return Err(
            "a seleção ao vivo exige GNOME Wayland, modo rect e sem atraso; \
             use --timing frozen"
                .to_string(),
        );
    }
    Ok(decision.effective == EffectiveTiming::Live)
}

/// Trabalho pendente de cópia para a área de transferência executado imediatamente após o loop UI encerrar.
/// Armazena: `png_bytes`, `snip_path` | Principais métodos: nenhum (estrutura de transferência)
#[derive(Debug, Clone)]
struct ClipboardJob {
    png_bytes: Vec<u8>,
    snip_path: PathBuf,
    /// Cópia sem editor nem arquivo: a notificação edita a partir da memória.
    offer_memory_edit: bool,
}

/// Wrapper clonável com mutex assíncrono em torno da gravação de tela ativa.
/// Armazena: `Arc<tokio::sync::Mutex<Option<ActiveRecording>>>` | Principais métodos: `Debug::fmt`
#[derive(Clone)]
struct SharedRecording(Arc<tokio::sync::Mutex<Option<ActiveRecording>>>);

impl std::fmt::Debug for SharedRecording {
    /// Formata uma representação opaca de `SharedRecording` para logs e depuração.
    /// Input: `&self`, `f` (`&mut std::fmt::Formatter<'_>`) | Output: `std::fmt::Result`
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("SharedRecording").finish()
    }
}

/// Wrapper clonável com mutex assíncrono em torno da gravação preparada para iniciar após o aviso.
/// Armazena: `Arc<tokio::sync::Mutex<Option<PreparedRecording>>>` | Principais métodos: `Debug::fmt`
#[derive(Clone)]
struct SharedPreparedRecording(Arc<tokio::sync::Mutex<Option<PreparedRecording>>>);

impl std::fmt::Debug for SharedPreparedRecording {
    /// Formata uma representação opaca de `SharedPreparedRecording` para logs e depuração.
    /// Input: `&self`, `f` (`&mut std::fmt::Formatter<'_>`) | Output: `std::fmt::Result`
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("SharedPreparedRecording").finish()
    }
}

/// Pacote retornado ao iniciar uma gravação reunindo o controlador de vídeo e o canal da bandeja.
/// Armazena: `recording`, `tray`, `tray_rx` | Principais métodos: `Debug::fmt`
#[derive(Clone)]
struct RecordingSessionBundle {
    recording: SharedRecording,
    tray: Option<RecordingTrayHandle>,
    tray_rx:
        Option<Arc<tokio::sync::Mutex<tokio::sync::mpsc::UnboundedReceiver<TrayRecordingCmd>>>>,
}

impl std::fmt::Debug for RecordingSessionBundle {
    /// Formata `RecordingSessionBundle` exibindo se há manipulador de bandeja acoplado.
    /// Input: `&self`, `f` (`&mut std::fmt::Formatter<'_>`) | Output: `std::fmt::Result`
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecordingSessionBundle")
            .field("has_tray", &self.tray.is_some())
            .finish()
    }
}

/// Identificador lógico do papel de cada janela aberta pelos daemons `iced` ou `iced_layershell`.
/// Armazena: variantes `DelayPill`, `Overlay`, `Editor`, `History`, `Home`, `RecordingToast`, `RecordingBar`, `RecordingDone` e `Error` | Principais métodos: nenhum (marcador `WindowInfoMarker` no Linux).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(target_os = "linux", derive(WindowInfoMarker))]
enum WindowInfo {
    DelayPill,
    Overlay(Option<OutputGeometryKey>),
    Editor,
    History,
    Home,
    RecordingToast,
    RecordingBar,
    RecordingDone,
    Error,
}

/// Chave equiparável usada para mapear uma janela de overlay ao nome de seu monitor físico.
/// Armazena: `name` (`String`) | Principais métodos: nenhum (tipo de chave)
#[derive(Debug, Clone, PartialEq, Eq)]
struct OutputGeometryKey {
    name: String,
}

/// Máquina de estados de alto nível da aplicação cobrindo atraso, overlay, contagem, gravação, saída, editor, histórico e tela inicial.
/// Armazena: variantes `DelayPill`, `Capturing`, `Overlay`, `StartingRecording`, `RecordingCountdown`, `Recording`, `RecordingDone`, `Exiting`, `Editor`, `History`, `Home` e `Error` | Principais métodos: nenhum (estado da aplicação)
#[derive(Debug, Clone)]
enum AppPhase {
    DelayPill {
        remaining_secs: u8,
        using_native: bool,
    },
    Capturing,
    Overlay(OverlayState),
    StartingRecording,
    RecordingCountdown {
        remaining_secs: u8,
    },
    Recording {
        elapsed_secs: u64,
        paused: bool,
        busy: bool,
        floating_bar_visible: bool,
    },
    RecordingDone {
        temp_path: PathBuf,
        default_save_path: PathBuf,
        duration_secs: u64,
        status: Option<String>,
        busy: bool,
        using_native: bool,
    },
    Exiting,
    Editor(EditorState),
    History(HistoryState),
    /// Tela inicial com o painel de Ajustes opcional.
    Home(Box<HomeScreen>),
    Error(String),
}

/// Eventos e comandos assíncronos trafegados no barramento central de mensagens `AppCore`.
/// Armazena: eventos de captura, overlay, editor, histórico, tela inicial, contagem, gravação, bandeja, janelas nativas GTK4, diálogos e encerramento | Principais métodos: nenhum (enumeração de mensagens)
#[derive(Debug, Clone)]
enum AppMessage {
    DelayTick,
    NativeDelayCancelled,
    Cancel,
    CaptureReady(
        AttemptId,
        Result<
            (
                CapturedImage,
                bool,
                Vec<WindowBounds>,
                Option<WaylandSourceBinding>,
            ),
            String,
        >,
    ),
    /// Janela escolhida no portal antes da contagem.
    #[cfg(target_os = "linux")]
    WindowAuthorized(AttemptId, Result<SharedWindowSession, String>),
    Overlay(OverlayMessage),
    Editor(EditorMessage),
    History(HistoryMessage),
    /// Mensagens da tela inicial e do painel de Ajustes.
    Home(HomeViewMessage),
    /// Falha ao disparar a captura a partir da tela inicial.
    HomeSpawnFailed(String),
    RecordingPrepared(Result<SharedPreparedRecording, String>),
    RecordingCountdownTick,
    RecordingStarted(Result<RecordingSessionBundle, String>),
    RecordingTick,
    TogglePauseRecording,
    PauseToggled(Result<bool, String>),
    TrayRecordingEvent(Option<TrayRecordingCmd>),
    NativeBarEvent(Option<native_ui::NativeBarEvent>),
    NativeDoneEvent(Option<native_ui::NativeDoneEvent>),
    NativeEditorEvent(Option<native_ui::NativeEditorEvent>),
    NativeHistoryEvent(Option<native_ui::NativeHistoryEvent>),
    StopRecording,
    RecordingStopped(Result<(PathBuf, u64), String>),
    SaveRecordingDefault,
    SaveRecordingAs,
    SaveRecordingDone(Result<Option<PathBuf>, String>),
    DiscardRecording,
    FinishExit,
    ConfirmKey,
    WindowClosed(iced::window::Id),
    /// Atalho `Ctrl+O` (abrir imagem) em uma janela Iced.
    OpenShortcut,
    /// Atalho `Ctrl+V` (colar imagem) em uma janela Iced.
    PasteShortcut,
    /// Arquivo solto sobre uma janela Iced.
    FileDropped(PathBuf),
    /// Resposta do seletor de arquivos aberto por `Ctrl+O` no editor.
    EditorFilePicked(Result<Option<PathBuf>, String>),
}

/// Sessão de janela aberta no portal, guardada até o fim da contagem.
/// Armazena: a sessão, retirada uma única vez | Principais métodos: `Debug::fmt`
#[cfg(target_os = "linux")]
#[derive(Clone)]
struct SharedWindowSession(Arc<std::sync::Mutex<Option<WaylandScreencastSession>>>);

#[cfg(target_os = "linux")]
impl std::fmt::Debug for SharedWindowSession {
    /// Representação opaca da sessão para logs.
    /// Input: `&self`, formatador | Output: `std::fmt::Result`
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("SharedWindowSession").finish()
    }
}

/// Continuação de uma seleção ao vivo que precisa da interface: contagem ou janela do sistema.
/// Armazena: atraso, modo e área já escolhida | Principais métodos: nenhum (tipo de dados).
struct LiveBoot {
    delay_secs: u8,
    mode: CaptureMode,
    selection: Option<Selection>,
    record: Option<(
        recorder::RecordingTarget,
        bool,
        bool,
        Option<WaylandSourceBinding>,
    )>,
}

/// Quadro congelado e o que o seletor precisa saber sobre a fonte.
/// Armazena: imagem, suporte a janela e janelas enumeradas | Principais métodos: nenhum (tipo de dados).
struct FrozenFrame {
    image: CapturedImage,
    supports_window: bool,
    windows: Vec<WindowBounds>,
}

/// Núcleo de estado e lógica compartilhado entre os daemons `IcedApp` e `LayerShellApp`.
/// Armazena: `phase`, `mode`, `delay_secs`, `config`, `store`, `windows`, `outputs`, `wayland_binding`, `coordinator`, `frame`, `selection_delay`, `pending_selection`, `window_session`, `counted`, `live_boot`, `preselected`, `origin`, `after`, `private`, `pending_clipboard`, `is_wayland`, `uses_layershell`, `system_dark`, `capture_lock`, `prepared_recording`, `active_recording`, `recording_tray`, `recording_tray_rx`, `native_delay`, `native_bar`, `native_bar_rx`, `native_done`, `native_done_rx`, `native_editor`, `native_editor_rx`, `native_history`, `native_history_rx` | Principais métodos: `new`, `initial_iced_task`, `update_core`, `view_core`, `open_editor_window`, `open_history_window`, `open_error_window`, `current_dark_theme`
struct AppCore {
    phase: AppPhase,
    mode: CaptureMode,
    delay_secs: u8,
    config: AppConfig,
    store: SnipStore,
    windows: HashMap<iced::window::Id, WindowInfo>,
    outputs: Vec<OutputGeometry>,
    wayland_binding: Option<WaylandSourceBinding>,
    /// Coordenador da captura congelada.
    coordinator: CaptureCoordinator,
    /// Quadro congelado da tentativa em curso, mantido até a entrega.
    frame: Option<FrozenFrame>,
    /// Atraso marcado no seletor, contado depois da próxima seleção.
    selection_delay: u8,
    /// Área já escolhida, à espera do quadro posterior à contagem.
    pending_selection: Option<Selection>,
    /// Janela escolhida no portal antes da contagem.
    #[cfg(target_os = "linux")]
    window_session: Option<SharedWindowSession>,
    /// Indica que houve contagem, para o diálogo sair da tela antes da leitura.
    counted: bool,
    /// Continuação pendente de uma seleção ao vivo.
    live_boot: Option<LiveBoot>,
    /// Recorte já selecionado ao vivo, entregue na inicialização.
    preselected: Option<CapturedImage>,
    /// Origem da captura, que define o destino padrão.
    origin: EntryPoint,
    /// Destino escolhido na linha de comando.
    after: Option<AfterCapture>,
    /// Modo privado efetivo desta execução.
    private: bool,
    #[cfg(not(target_os = "linux"))]
    pending_clipboard: Arc<Mutex<Option<ClipboardJob>>>,
    is_wayland: bool,
    /// Indica o runner layer-shell, que abre o seletor por superfície própria.
    uses_layershell: bool,
    system_dark: bool,
    capture_lock: Option<File>,
    prepared_recording: Option<SharedPreparedRecording>,
    active_recording: Option<SharedRecording>,
    recording_tray: Option<RecordingTrayHandle>,
    recording_tray_rx:
        Option<Arc<tokio::sync::Mutex<tokio::sync::mpsc::UnboundedReceiver<TrayRecordingCmd>>>>,
    native_delay: Option<native_ui::NativeDelayHandle>,
    native_bar: Option<native_ui::NativeBarHandle>,
    native_bar_rx: Option<
        Arc<tokio::sync::Mutex<tokio::sync::mpsc::UnboundedReceiver<native_ui::NativeBarEvent>>>,
    >,
    native_done: Option<native_ui::NativeDoneHandle>,
    native_done_rx: Option<
        Arc<tokio::sync::Mutex<tokio::sync::mpsc::UnboundedReceiver<native_ui::NativeDoneEvent>>>,
    >,
    native_editor: Option<native_ui::NativeEditorHandle>,
    native_editor_rx: Option<
        Arc<tokio::sync::Mutex<tokio::sync::mpsc::UnboundedReceiver<native_ui::NativeEditorEvent>>>,
    >,
    native_history: Option<native_ui::NativeHistoryHandle>,
    native_history_rx: Option<
        Arc<
            tokio::sync::Mutex<tokio::sync::mpsc::UnboundedReceiver<native_ui::NativeHistoryEvent>>,
        >,
    >,
}

impl AppCore {
    /// Constrói a instância inicial de `AppCore` a partir dos argumentos resolvidos, configuração e travas.
    /// Input: `initial_phase`, `mode`, `delay_secs`, `config`, `store`, `pending_clipboard`, `is_wayland`, `system_dark`, `capture_lock` | Output: instância de `AppCore`
    #[allow(clippy::too_many_arguments)]
    fn new(
        initial_phase: AppPhase,
        mode: CaptureMode,
        delay_secs: u8,
        config: AppConfig,
        store: SnipStore,
        #[cfg(not(target_os = "linux"))] pending_clipboard: Arc<Mutex<Option<ClipboardJob>>>,
        is_wayland: bool,
        system_dark: bool,
        capture_lock: Option<File>,
    ) -> Self {
        Self {
            phase: initial_phase,
            mode,
            delay_secs,
            config,
            store,
            windows: HashMap::new(),
            outputs: Vec::new(),
            wayland_binding: None,
            coordinator: CaptureCoordinator::new(),
            frame: None,
            selection_delay: 0,
            pending_selection: None,
            #[cfg(target_os = "linux")]
            window_session: None,
            counted: false,
            live_boot: None,
            preselected: None,
            origin: EntryPoint::Window,
            after: None,
            private: false,
            #[cfg(not(target_os = "linux"))]
            pending_clipboard,
            is_wayland,
            uses_layershell: false,
            system_dark,
            capture_lock,
            prepared_recording: None,
            active_recording: None,
            recording_tray: None,
            recording_tray_rx: None,
            native_delay: None,
            native_bar: None,
            native_bar_rx: None,
            native_done: None,
            native_done_rx: None,
            native_editor: None,
            native_editor_rx: None,
            native_history: None,
            native_history_rx: None,
        }
    }

    /// Prepara a gravação do alvo escolhido e entra na fase de início.
    /// Input: alvo e opções de áudio | Output: tarefa que entrega `RecordingPrepared`.
    fn start_recording(
        &mut self,
        target: recorder::RecordingTarget,
        with_system_audio: bool,
        with_mic: bool,
    ) -> Task<AppMessage> {
        self.phase = AppPhase::StartingRecording;
        let is_wayland = self.is_wayland;
        let wayland_binding = Clone::clone(&self.wayland_binding);
        Task::perform(
            async move {
                let rec = recorder::prepare_recording(
                    is_wayland,
                    target,
                    with_system_audio,
                    with_mic,
                    wayland_binding.as_ref(),
                )
                .await?;
                Ok(SharedPreparedRecording(Arc::new(tokio::sync::Mutex::new(
                    Some(rec),
                ))))
            },
            AppMessage::RecordingPrepared,
        )
    }

    /// Dispara as janelas e tarefas assíncronas iniciais ao subir o runner `iced::daemon`.
    /// Input: `&mut self` | Output: `Task<AppMessage>` de boot
    fn initial_iced_task(&mut self) -> Task<AppMessage> {
        let startup_err = match &self.phase {
            AppPhase::Error(err) => Some(err.clone()),
            _ => None,
        };
        if let Some(err) = startup_err {
            return self.open_error_window(err);
        }

        if matches!(self.phase, AppPhase::Editor(_)) {
            if let AppPhase::Editor(editor) =
                std::mem::replace(&mut self.phase, AppPhase::Capturing)
            {
                return self.open_editor_window(editor);
            }
        }
        if matches!(self.phase, AppPhase::Home(_)) {
            return self.open_home_window();
        }
        if matches!(self.phase, AppPhase::History(_)) {
            return self.open_history_window();
        }

        if let Some(image) = self.preselected.take() {
            return self.handle_captured_rgba(image.rgba, image.width, image.height);
        }
        if let Some(boot) = self.live_boot.take() {
            if let Some((target, with_system_audio, with_mic, binding)) = boot.record {
                self.wayland_binding = binding;
                return self.start_recording(target, with_system_audio, with_mic);
            }
            self.mode = boot.mode;
            self.selection_delay = boot.delay_secs;
            let task = self.begin_capture(boot.delay_secs);
            // Depois de `begin_capture`, que descarta seleções de tentativas anteriores.
            self.pending_selection = boot.selection;
            return task;
        }
        match &self.phase {
            AppPhase::Capturing => self.begin_capture(self.delay_secs),
            AppPhase::DelayPill { .. }
            | AppPhase::Editor(_)
            | AppPhase::History(_)
            | AppPhase::Home(_)
            | AppPhase::Overlay(_)
            | AppPhase::StartingRecording
            | AppPhase::RecordingCountdown { .. }
            | AppPhase::Recording { .. }
            | AppPhase::RecordingDone { .. }
            | AppPhase::Exiting
            | AppPhase::Error(_) => Task::none(),
        }
    }

    /// Função de transição central que processa `AppMessage` e coordena janelas, captura, gravação, editor e histórico.
    /// Input: `&mut self`, `msg` (`AppMessage`), `use_layershell` (`bool`) | Output: `Task<AppMessage>` com comandos assíncronos resultantes
    fn update_core(&mut self, msg: AppMessage, use_layershell: bool) -> Task<AppMessage> {
        match msg {
            AppMessage::DelayTick => {
                if let AppPhase::DelayPill { remaining_secs, .. } = &mut self.phase {
                    if *remaining_secs > 1 {
                        *remaining_secs -= 1;
                        if let Some(handle) = &self.native_delay {
                            handle.update_secs(*remaining_secs);
                        }
                        return schedule_delay_tick();
                    }
                    if let Some(attempt) = self.coordinator.attempt() {
                        return self.dispatch(CaptureEvent::DelayElapsed(attempt));
                    }
                }
                Task::none()
            }
            AppMessage::NativeDelayCancelled => {
                if matches!(self.phase, AppPhase::DelayPill { .. }) {
                    self.close_native_delay();
                    let release = self.dispatch(CaptureEvent::Cancel);
                    return Task::batch([release, iced::exit()]);
                }
                Task::none()
            }
            AppMessage::OpenShortcut => match &self.phase {
                AppPhase::Home(screen) if screen.settings.is_none() => Task::done(
                    AppMessage::Home(HomeViewMessage::Home(HomeMessage::OpenFile)),
                ),
                AppPhase::Editor(_) if self.native_editor.is_none() => Task::perform(
                    image_sources::pick_image_file(),
                    AppMessage::EditorFilePicked,
                ),
                _ => Task::none(),
            },
            AppMessage::PasteShortcut => match &self.phase {
                AppPhase::Home(screen) if screen.settings.is_none() => {
                    Task::done(AppMessage::Home(HomeViewMessage::Home(HomeMessage::Paste)))
                }
                _ => Task::none(),
            },
            AppMessage::FileDropped(path) => match &self.phase {
                AppPhase::Home(_) => {
                    Task::done(AppMessage::Home(HomeViewMessage::FileDropped(path)))
                }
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
            AppMessage::Cancel => {
                if let AppPhase::Editor(ed) = &mut self.phase {
                    if !ed.curve_waypoints.is_empty() {
                        ed.update(EditorMessage::CancelCurve);
                        return Task::none();
                    }
                }
                if matches!(self.phase, AppPhase::Recording { .. } | AppPhase::Exiting) {
                    // Do not abort active recordings or interrupt folder opening on Escape.
                    Task::none()
                } else if matches!(self.phase, AppPhase::RecordingCountdown { .. }) {
                    self.cancel_prepared_recording_task()
                } else {
                    self.close_native_delay();
                    self.close_native_editor();
                    self.close_native_history();
                    let release = self.dispatch(CaptureEvent::Cancel);
                    Task::batch([release, self.discard_recording_task()])
                }
            }
            AppMessage::ConfirmKey => {
                if let AppPhase::Editor(ed) = &mut self.phase {
                    if !ed.curve_waypoints.is_empty() {
                        ed.update(EditorMessage::FinishCurve);
                    }
                }
                Task::none()
            }
            AppMessage::WindowClosed(id) => {
                let closed_info = self.windows.remove(&id);
                if matches!(self.phase, AppPhase::RecordingCountdown { .. }) {
                    if matches!(closed_info, Some(WindowInfo::RecordingToast)) {
                        return self.cancel_prepared_recording_task();
                    }
                    return Task::none();
                }
                if matches!(self.phase, AppPhase::Recording { .. }) {
                    if matches!(closed_info, Some(WindowInfo::RecordingToast)) {
                        return Task::none();
                    }
                    let has_bar = self.native_bar.is_some()
                        || self
                            .windows
                            .values()
                            .any(|w| matches!(w, WindowInfo::RecordingBar));
                    if !has_bar {
                        if self.recording_tray.is_some() {
                            if let AppPhase::Recording {
                                floating_bar_visible,
                                ..
                            } = &mut self.phase
                            {
                                *floating_bar_visible = false;
                            }
                            return self.update_tray_task();
                        } else if self.windows.is_empty() {
                            return self.stop_recording_task();
                        }
                    }
                    return Task::none();
                }
                let has_native_window = self.native_done.is_some()
                    || self.native_delay.is_some()
                    || self.native_editor.is_some()
                    || self.native_history.is_some();
                if self.windows.is_empty()
                    && !has_native_window
                    && !matches!(
                        self.phase,
                        AppPhase::Capturing | AppPhase::StartingRecording | AppPhase::Exiting
                    )
                {
                    if let AppPhase::RecordingDone { temp_path, .. } = &self.phase {
                        let _ = std::fs::remove_file(temp_path);
                    }
                    return iced::exit();
                }
                Task::none()
            }
            AppMessage::CaptureReady(attempt, res) => {
                // Resposta de uma tentativa cancelada ou substituída é descartada.
                if self.coordinator.attempt() != Some(attempt) {
                    return Task::none();
                }
                match res {
                    Ok((image, supports_window, windows, wayland_binding)) => {
                        self.wayland_binding = wayland_binding;
                        self.frame = Some(FrozenFrame {
                            image,
                            supports_window,
                            windows,
                        });
                        self.dispatch_with(CaptureEvent::FrameReady(attempt), use_layershell)
                    }
                    Err(err) => {
                        warn!(error = %err, "capture failed or cancelled");
                        let failure = if err.to_ascii_lowercase().contains("cancelled") {
                            CaptureFailure::Cancelled
                        } else {
                            CaptureFailure::Backend(err)
                        };
                        self.dispatch(CaptureEvent::Failed { attempt, failure })
                    }
                }
            }
            #[cfg(target_os = "linux")]
            AppMessage::WindowAuthorized(attempt, result) => {
                if self.coordinator.attempt() != Some(attempt) {
                    return Task::none();
                }
                match result {
                    Ok(session) => {
                        self.window_session = Some(session);
                        self.dispatch_with(CaptureEvent::SourceReady(attempt), use_layershell)
                    }
                    Err(err) => {
                        warn!(error = %err, "window selection failed or cancelled");
                        let failure = if err.to_ascii_lowercase().contains("cancelled") {
                            CaptureFailure::Cancelled
                        } else {
                            CaptureFailure::Backend(err)
                        };
                        self.dispatch(CaptureEvent::Failed { attempt, failure })
                    }
                }
            }
            AppMessage::Overlay(ov_msg) => {
                let AppPhase::Overlay(overlay) = &mut self.phase else {
                    return Task::none();
                };
                if let OverlayMessage::SetDelay(secs) = ov_msg {
                    self.selection_delay = secs;
                }
                let outcome = overlay.update(ov_msg);
                let attempt = self.coordinator.attempt();
                match outcome {
                    Some(OverlayOutcome::Selected(selection)) => match attempt {
                        Some(attempt) => self.dispatch(CaptureEvent::Confirmed {
                            attempt,
                            selection,
                            surfaces: Vec::new(),
                        }),
                        None => Task::none(),
                    },
                    Some(OverlayOutcome::Delayed {
                        delay_secs,
                        selection,
                    }) => match attempt {
                        Some(attempt) => {
                            self.frame = None;
                            self.pending_selection = Some(selection);
                            self.dispatch(CaptureEvent::DelayConfirmed {
                                attempt,
                                delay_secs,
                                surfaces: Vec::new(),
                            })
                        }
                        None => Task::none(),
                    },
                    Some(OverlayOutcome::CaptureWindowPortal) => {
                        let release = self.dispatch(CaptureEvent::Cancel);
                        // O seletor em tela cheia esconderia a caixa de escolha do sistema.
                        let close_old = self.close_all_windows_task();
                        self.mode = CaptureMode::Window;
                        // Com atraso, a janela é escolhida antes e a contagem vem depois.
                        Task::batch([release, close_old, self.begin_capture(self.selection_delay)])
                    }
                    Some(OverlayOutcome::StartRecording {
                        target,
                        with_system_audio,
                        with_mic,
                    }) => {
                        let release = self.dispatch(CaptureEvent::Cancel);
                        self.frame = None;
                        let close_old = self.close_all_windows_task();
                        let prepare_task =
                            self.start_recording(target, with_system_audio, with_mic);
                        Task::batch([release, close_old, prepare_task])
                    }
                    Some(OverlayOutcome::Cancelled) => {
                        let release = self.dispatch(CaptureEvent::Cancel);
                        Task::batch([release, iced::exit()])
                    }
                    None => Task::none(),
                }
            }
            AppMessage::Editor(ed_msg) => {
                let is_save_completed = matches!(ed_msg, EditorMessage::SaveCompleted(_));
                let action = {
                    let AppPhase::Editor(editor) = &mut self.phase else {
                        return Task::none();
                    };
                    editor.update(ed_msg)
                };
                if is_save_completed {
                    if let (AppPhase::Editor(editor), Some(handle)) =
                        (&self.phase, &self.native_editor)
                    {
                        handle.sync_scene(&editor.scene, editor.status_text.as_deref());
                    }
                }
                match action {
                    Some(EditorAction::CopyAndExit(png_bytes)) => {
                        let status = if self.copy_editor_png_task(png_bytes) {
                            "Copied to clipboard"
                        } else {
                            "Copy failed"
                        };
                        if let AppPhase::Editor(editor) = &mut self.phase {
                            editor.status_text = Some(status.to_string());
                        }
                        Task::none()
                    }
                    Some(EditorAction::NewCapture) => self.new_capture(),
                    Some(EditorAction::OpenHistory) => self.open_history_window(),
                    Some(EditorAction::OpenSettings) => self.open_settings_process(),
                    Some(EditorAction::RunSaveAs {
                        base_rgba,
                        width,
                        height,
                        scene,
                    }) => {
                        let config = self.config_for_save();
                        Task::perform(
                            async move {
                                let res = save_dialog::save_with_preferences(
                                    base_rgba, width, height, scene, config,
                                )
                                .await;
                                if let Ok(Some(ref saved_path)) = res {
                                    open_saved_folder(saved_path.clone()).await;
                                }
                                res
                            },
                            |res| AppMessage::Editor(EditorMessage::SaveCompleted(res)),
                        )
                    }
                    Some(EditorAction::PickCustomColor { slot, initial }) => Task::perform(
                        async move { (slot, pick_color_via_system(initial).await) },
                        |(slot, col)| {
                            AppMessage::Editor(EditorMessage::CustomColorPicked(slot, col))
                        },
                    ),
                    None => Task::none(),
                }
            }
            AppMessage::NativeEditorEvent(Some(ev)) => {
                if !matches!(self.phase, AppPhase::Editor(_)) {
                    return Task::none();
                }
                let mut rearm = true;
                let task = match ev {
                    native_ui::NativeEditorEvent::PushOp(op) => {
                        if let AppPhase::Editor(editor) = &mut self.phase {
                            editor.scene.push_op(op);
                            editor.status_text = None;
                            if let Some(handle) = &self.native_editor {
                                handle.sync_scene(&editor.scene, editor.status_text.as_deref());
                            }
                        }
                        Task::none()
                    }
                    native_ui::NativeEditorEvent::Erase { x, y, radius } => {
                        if let AppPhase::Editor(editor) = &mut self.phase {
                            if editor.scene.erase_at(Point::new(x, y), radius) {
                                editor.status_text = None;
                                if let Some(handle) = &self.native_editor {
                                    handle.sync_scene(&editor.scene, editor.status_text.as_deref());
                                }
                            }
                        }
                        Task::none()
                    }
                    native_ui::NativeEditorEvent::SetCrop(crop) => {
                        if let AppPhase::Editor(editor) = &mut self.phase {
                            editor.scene.set_crop(crop);
                            editor.status_text = None;
                            if let Some(handle) = &self.native_editor {
                                handle.sync_scene(&editor.scene, editor.status_text.as_deref());
                            }
                        }
                        Task::none()
                    }
                    native_ui::NativeEditorEvent::Undo => {
                        if let AppPhase::Editor(editor) = &mut self.phase {
                            if editor.scene.undo() {
                                if let Some(handle) = &self.native_editor {
                                    handle.sync_scene(&editor.scene, editor.status_text.as_deref());
                                }
                            }
                        }
                        Task::none()
                    }
                    native_ui::NativeEditorEvent::Redo => {
                        if let AppPhase::Editor(editor) = &mut self.phase {
                            if editor.scene.redo() {
                                if let Some(handle) = &self.native_editor {
                                    handle.sync_scene(&editor.scene, editor.status_text.as_deref());
                                }
                            }
                        }
                        Task::none()
                    }
                    native_ui::NativeEditorEvent::Copy => {
                        let rendered = if let AppPhase::Editor(editor) = &self.phase {
                            render_and_export(
                                &editor.base_rgba,
                                editor.width,
                                editor.height,
                                &editor.scene,
                                ExportFormat::Png,
                            )
                        } else {
                            return Task::none();
                        };
                        match rendered {
                            Ok(png_bytes) => {
                                let status = if self.copy_editor_png_task(png_bytes) {
                                    "Copied to clipboard"
                                } else {
                                    "Copy failed"
                                };
                                if let AppPhase::Editor(editor) = &mut self.phase {
                                    editor.status_text = Some(status.to_string());
                                }
                            }
                            Err(err) => {
                                if let AppPhase::Editor(editor) = &mut self.phase {
                                    editor.status_text = Some(format!("Export failed: {err}"));
                                }
                            }
                        }
                        if let (AppPhase::Editor(editor), Some(handle)) =
                            (&self.phase, &self.native_editor)
                        {
                            handle.sync_scene(&editor.scene, editor.status_text.as_deref());
                        }
                        Task::none()
                    }
                    native_ui::NativeEditorEvent::Save => {
                        let AppPhase::Editor(editor) = &self.phase else {
                            return Task::none();
                        };
                        let base_rgba = editor.base_rgba.clone();
                        let width = editor.width;
                        let height = editor.height;
                        let scene = editor.scene.clone();
                        let config = self.config_for_save();
                        Task::perform(
                            async move {
                                let res = save_dialog::save_with_preferences(
                                    base_rgba, width, height, scene, config,
                                )
                                .await;
                                if let Ok(Some(ref saved_path)) = res {
                                    open_saved_folder(saved_path.clone()).await;
                                }
                                res
                            },
                            |res| AppMessage::Editor(EditorMessage::SaveCompleted(res)),
                        )
                    }
                    native_ui::NativeEditorEvent::NewCapture => {
                        let task = self.new_capture();
                        rearm = self.native_editor.is_some();
                        task
                    }
                    native_ui::NativeEditorEvent::OpenHistory => {
                        rearm = false;
                        self.open_history_window()
                    }
                    native_ui::NativeEditorEvent::OpenSettings => self.open_settings_process(),
                    native_ui::NativeEditorEvent::OpenFile => Task::perform(
                        image_sources::pick_image_file(),
                        AppMessage::EditorFilePicked,
                    ),
                    native_ui::NativeEditorEvent::OpenPath(path) => {
                        self.open_file_in_new_editor(path)
                    }
                    native_ui::NativeEditorEvent::Closed => {
                        rearm = false;
                        self.close_native_editor();
                        iced::exit()
                    }
                };
                if rearm {
                    if let Some(rx) = self.native_editor_rx.clone() {
                        return Task::batch([task, listen_native_editor(rx)]);
                    }
                }
                task
            }
            AppMessage::NativeEditorEvent(None) => {
                if self.native_editor.is_some() && matches!(self.phase, AppPhase::Editor(_)) {
                    self.close_native_editor();
                    return iced::exit();
                }
                Task::none()
            }
            AppMessage::History(hist_msg) => {
                let AppPhase::History(history) = &mut self.phase else {
                    return Task::none();
                };
                match history.update(hist_msg) {
                    Some(HistoryAction::CopyPng { path, png_bytes }) => {
                        if self.publish_clipboard(ClipboardJob {
                            png_bytes,
                            snip_path: path,
                            offer_memory_edit: false,
                        }) {
                            iced::exit()
                        } else {
                            self.open_error_window("Copy failed".to_string())
                        }
                    }
                    Some(HistoryAction::OpenEditor(path)) => {
                        match EditorState::from_png_file(&path) {
                            Ok(editor) => self.open_editor_window(
                                editor.with_theme(UiTheme::from_dark(self.system_dark)),
                            ),
                            Err(err) => self.open_error_window(err),
                        }
                    }
                    None => Task::none(),
                }
            }
            AppMessage::Home(msg) => {
                let AppPhase::Home(screen) = &mut self.phase else {
                    return Task::none();
                };
                let stamp = home_stamp();
                match screen.update(msg, &stamp) {
                    Some(HomeEffect::StartCapture(args)) => {
                        // A fase precisa sair antes de fechar as janelas, para o `WindowClosed`
                        // final não encerrar o app antes do disparo do processo filho.
                        self.phase = AppPhase::Exiting;
                        let close = self.close_all_windows_task();
                        let spawn = Task::perform(
                            async move {
                                tokio::time::sleep(Duration::from_millis(250)).await;
                                spawn_capture(&args)
                            },
                            |res| match res {
                                Ok(()) => AppMessage::FinishExit,
                                Err(err) => AppMessage::HomeSpawnFailed(err),
                            },
                        );
                        Task::batch([close, spawn])
                    }
                    Some(HomeEffect::PickFile) => {
                        Task::perform(image_sources::pick_image_file(), |res| {
                            AppMessage::Home(HomeViewMessage::FilePicked(res))
                        })
                    }
                    Some(HomeEffect::PickSaveDir) => {
                        Task::perform(image_sources::pick_folder(), |res| {
                            AppMessage::Home(HomeViewMessage::SaveDirPicked(res))
                        })
                    }
                    Some(HomeEffect::Paste) => {
                        Task::perform(image_sources::read_clipboard_image(), |res| {
                            AppMessage::Home(HomeViewMessage::ImageLoaded(res))
                        })
                    }
                    Some(HomeEffect::LoadFile(path)) => {
                        Task::perform(image_sources::read_image_file(path), |res| {
                            AppMessage::Home(HomeViewMessage::ImageLoaded(res))
                        })
                    }
                    Some(HomeEffect::OpenImage(img)) => self.open_editor_window(
                        EditorState::new(img.rgba, img.width, img.height)
                            .with_theme(UiTheme::from_dark(self.system_dark)),
                    ),
                    Some(HomeEffect::OpenHistory) => self.open_history_window(),
                    Some(HomeEffect::SaveConfig(cfg)) => Task::perform(
                        async move {
                            tokio::task::spawn_blocking(move || {
                                lx_snip_core::config::save_atomic(&cfg)
                                    .map(|()| cfg)
                                    .map_err(|e| e.to_string())
                            })
                            .await
                            .map_err(|e| e.to_string())
                            .and_then(|res| res)
                        },
                        |res| AppMessage::Home(HomeViewMessage::SettingsSaved(res)),
                    ),
                    Some(HomeEffect::ConfigChanged(cfg)) => {
                        self.system_dark = cfg
                            .theme
                            .resolve_dark(native_ui::detect_system_dark_theme());
                        self.config = cfg;
                        Task::none()
                    }
                    None => Task::none(),
                }
            }
            AppMessage::HomeSpawnFailed(err) => {
                self.open_error_window(format!("Não foi possível iniciar a captura: {err}"))
            }
            AppMessage::NativeHistoryEvent(Some(ev)) => {
                if !matches!(self.phase, AppPhase::History(_)) {
                    return Task::none();
                }
                let mut rearm = true;
                let task = match ev {
                    native_ui::NativeHistoryEvent::Refresh => {
                        if let Some(handle) = &self.native_history {
                            sync_history_to_native(handle, &self.store, None);
                        }
                        Task::none()
                    }
                    native_ui::NativeHistoryEvent::Copy(path) => match std::fs::read(&path) {
                        Ok(png_bytes) => {
                            if self.publish_clipboard(ClipboardJob {
                                png_bytes,
                                snip_path: path,
                                offer_memory_edit: false,
                            }) {
                                rearm = false;
                                self.close_native_history();
                                iced::exit()
                            } else {
                                if let Some(handle) = &self.native_history {
                                    sync_history_to_native(
                                        handle,
                                        &self.store,
                                        Some("Copy failed"),
                                    );
                                }
                                Task::none()
                            }
                        }
                        Err(err) => {
                            if let Some(handle) = &self.native_history {
                                sync_history_to_native(
                                    handle,
                                    &self.store,
                                    Some(&format!("Failed to read {}: {err}", path.display())),
                                );
                            }
                            Task::none()
                        }
                    },
                    native_ui::NativeHistoryEvent::Edit(path) => {
                        rearm = false;
                        match EditorState::from_png_file(&path) {
                            Ok(editor) => self.open_editor_window(
                                editor.with_theme(UiTheme::from_dark(self.system_dark)),
                            ),
                            Err(err) => {
                                self.close_native_history();
                                self.open_error_window(err)
                            }
                        }
                    }
                    native_ui::NativeHistoryEvent::Delete(path) => {
                        if let Err(err) = self.store.delete(&path) {
                            if let Some(handle) = &self.native_history {
                                sync_history_to_native(
                                    handle,
                                    &self.store,
                                    Some(&format!("Failed to delete: {err}")),
                                );
                            }
                        } else if let Some(handle) = &self.native_history {
                            sync_history_to_native(handle, &self.store, None);
                        }
                        Task::none()
                    }
                    native_ui::NativeHistoryEvent::Closed => {
                        rearm = false;
                        self.close_native_history();
                        iced::exit()
                    }
                };
                if rearm {
                    if let Some(rx) = self.native_history_rx.clone() {
                        return Task::batch([task, listen_native_history(rx)]);
                    }
                }
                task
            }
            AppMessage::NativeHistoryEvent(None) => {
                if self.native_history.is_some() && matches!(self.phase, AppPhase::History(_)) {
                    self.close_native_history();
                    return iced::exit();
                }
                Task::none()
            }
            AppMessage::RecordingPrepared(res) => match res {
                Ok(prepared) => {
                    if native_ui::should_use_native_gtk() {
                        self.phase = AppPhase::StartingRecording;
                        return Task::perform(
                            async move {
                                let toast_res =
                                    tokio::task::spawn_blocking(native_ui::run_recording_toast)
                                        .await;
                                match toast_res {
                                    Ok(Ok(false)) => {
                                        if let Some(rec) = prepared.0.lock().await.take() {
                                            rec.cancel().await;
                                        }
                                        return Err("cancelled".to_string());
                                    }
                                    Ok(Ok(true)) => {
                                        // Wait briefly so the compositor finishes unmapping the countdown window before frame #1.
                                        tokio::time::sleep(Duration::from_millis(180)).await;
                                    }
                                    Ok(Err(err)) => {
                                        warn!(error = %err, "native countdown toast failed; starting recording immediately");
                                    }
                                    Err(err) => {
                                        warn!(error = %err, "native countdown toast task panicked; starting recording immediately");
                                    }
                                }
                                start_prepared_recording_bundle(prepared).await
                            },
                            AppMessage::RecordingStarted,
                        );
                    }
                    self.prepared_recording = Some(prepared);
                    self.phase = AppPhase::RecordingCountdown { remaining_secs: 2 };
                    let (id, open_task) = iced::window::open(iced::window::Settings {
                        size: Size::new(480.0, 84.0),
                        decorations: true,
                        resizable: false,
                        level: iced::window::Level::AlwaysOnTop,
                        ..Default::default()
                    });
                    self.windows.insert(id, WindowInfo::RecordingToast);
                    Task::batch([open_task.discard(), schedule_recording_countdown_tick(1000)])
                }
                Err(err) => {
                    warn!(error = %err, "recording failed to prepare");
                    if err.to_ascii_lowercase().contains("cancelled") {
                        iced::exit()
                    } else {
                        self.open_error_window(err)
                    }
                }
            },
            AppMessage::RecordingCountdownTick => {
                let AppPhase::RecordingCountdown { remaining_secs } = &mut self.phase else {
                    return Task::none();
                };
                if *remaining_secs > 1 {
                    *remaining_secs -= 1;
                    schedule_recording_countdown_tick(1000)
                } else if *remaining_secs == 1 {
                    *remaining_secs = 0;
                    schedule_recording_countdown_tick(250)
                } else {
                    let close_toast =
                        self.close_windows_where(|info| matches!(info, WindowInfo::RecordingToast));
                    self.phase = AppPhase::StartingRecording;
                    let Some(prepared) = self.prepared_recording.take() else {
                        return iced::exit();
                    };
                    let start_task = Task::perform(
                        async move {
                            tokio::time::sleep(Duration::from_millis(180)).await;
                            start_prepared_recording_bundle(prepared).await
                        },
                        AppMessage::RecordingStarted,
                    );
                    Task::batch([close_toast, start_task])
                }
            }
            AppMessage::RecordingStarted(res) => match res {
                Ok(bundle) => {
                    let has_tray = bundle.tray.is_some();
                    self.active_recording = Some(bundle.recording);
                    self.recording_tray = bundle.tray;
                    self.recording_tray_rx = bundle.tray_rx.clone();
                    let floating_bar_visible = !has_tray;
                    self.phase = AppPhase::Recording {
                        elapsed_secs: 0,
                        paused: false,
                        busy: false,
                        floating_bar_visible,
                    };

                    let mut tasks = vec![schedule_recording_tick()];
                    if let Some(rx) = bundle.tray_rx {
                        tasks.push(listen_tray_cmd(rx));
                    }
                    if has_tray {
                        tasks.push(self.update_tray_task());
                    } else {
                        tasks.push(self.open_recording_bar_window());
                    }
                    Task::batch(tasks)
                }
                Err(err) => {
                    warn!(error = %err, "recording failed to start");
                    if err.to_ascii_lowercase().contains("cancelled") {
                        iced::exit()
                    } else {
                        self.open_error_window(err)
                    }
                }
            },
            AppMessage::RecordingTick => {
                if let AppPhase::Recording {
                    elapsed_secs,
                    paused,
                    busy,
                    ..
                } = &mut self.phase
                {
                    if !*paused && !*busy {
                        let exited = self.active_recording.as_ref().is_some_and(|shared| {
                            shared.0.try_lock().is_ok_and(|g| {
                                g.as_ref().is_some_and(ActiveRecording::has_child_exited)
                            })
                        });
                        if exited {
                            warn!("recording subprocess exited unexpectedly; finalizing recording");
                            return self.stop_recording_task();
                        }
                        *elapsed_secs += 1;
                    }
                    self.sync_recording_bar();
                    return Task::batch([schedule_recording_tick(), self.update_tray_task()]);
                }
                Task::none()
            }
            AppMessage::TogglePauseRecording => self.toggle_pause_task(),
            AppMessage::PauseToggled(res) => match res {
                Ok(now_paused) => {
                    if let AppPhase::Recording { paused, busy, .. } = &mut self.phase {
                        *paused = now_paused;
                        *busy = false;
                    }
                    self.sync_recording_bar();
                    self.update_tray_task()
                }
                Err(err) => {
                    warn!(error = %err, "failed to toggle recording pause");
                    if let AppPhase::Recording { busy, .. } = &mut self.phase {
                        *busy = false;
                    }
                    self.sync_recording_bar();
                    Task::none()
                }
            },
            AppMessage::TrayRecordingEvent(Some(cmd)) => {
                if !matches!(self.phase, AppPhase::Recording { .. }) {
                    return Task::none();
                }
                match cmd {
                    TrayRecordingCmd::TogglePause => {
                        let pause_task = self.toggle_pause_task();
                        if let Some(rx) = self.recording_tray_rx.clone() {
                            Task::batch([pause_task, listen_tray_cmd(rx)])
                        } else {
                            pause_task
                        }
                    }
                    TrayRecordingCmd::Stop => self.stop_recording_task(),
                    TrayRecordingCmd::ToggleFloatingBar => {
                        let mut tasks = Vec::new();
                        let show = match &mut self.phase {
                            AppPhase::Recording {
                                floating_bar_visible,
                                ..
                            } => {
                                *floating_bar_visible = !*floating_bar_visible;
                                *floating_bar_visible
                            }
                            _ => false,
                        };
                        if show {
                            tasks.push(self.open_recording_bar_window());
                        } else {
                            tasks.push(self.close_recording_bar());
                        }
                        tasks.push(self.update_tray_task());
                        if let Some(rx) = self.recording_tray_rx.clone() {
                            tasks.push(listen_tray_cmd(rx));
                        }
                        Task::batch(tasks)
                    }
                }
            }
            AppMessage::TrayRecordingEvent(None) => Task::none(),
            AppMessage::NativeBarEvent(Some(ev)) => {
                if !matches!(self.phase, AppPhase::Recording { .. }) {
                    return Task::none();
                }
                match ev {
                    native_ui::NativeBarEvent::TogglePause => {
                        let task = self.toggle_pause_task();
                        if let Some(rx) = self.native_bar_rx.clone() {
                            Task::batch([task, listen_native_bar(rx)])
                        } else {
                            task
                        }
                    }
                    native_ui::NativeBarEvent::Stop => self.stop_recording_task(),
                    native_ui::NativeBarEvent::Closed => {
                        self.native_bar = None;
                        self.native_bar_rx = None;
                        if self.recording_tray.is_some() {
                            if let AppPhase::Recording {
                                floating_bar_visible,
                                ..
                            } = &mut self.phase
                            {
                                *floating_bar_visible = false;
                            }
                            self.update_tray_task()
                        } else {
                            self.stop_recording_task()
                        }
                    }
                }
            }
            AppMessage::NativeBarEvent(None) => {
                if self.native_bar.is_some() && matches!(self.phase, AppPhase::Recording { .. }) {
                    self.native_bar = None;
                    self.native_bar_rx = None;
                    if self.recording_tray.is_some() {
                        if let AppPhase::Recording {
                            floating_bar_visible,
                            ..
                        } = &mut self.phase
                        {
                            *floating_bar_visible = false;
                        }
                        return self.update_tray_task();
                    } else {
                        return self.stop_recording_task();
                    }
                }
                Task::none()
            }
            AppMessage::NativeDoneEvent(Some(ev)) => {
                if !matches!(self.phase, AppPhase::RecordingDone { .. }) {
                    return Task::none();
                }
                let task = match ev {
                    native_ui::NativeDoneEvent::Save => self.save_recording_default_task(),
                    native_ui::NativeDoneEvent::SaveAs => self.save_recording_as_task(),
                    native_ui::NativeDoneEvent::Discard => self.discard_recording_task(),
                };
                if let Some(rx) = self.native_done_rx.clone() {
                    Task::batch([task, listen_native_done(rx)])
                } else {
                    task
                }
            }
            AppMessage::NativeDoneEvent(None) => {
                if let AppPhase::RecordingDone {
                    using_native: true, ..
                } = &self.phase
                {
                    return self.discard_recording_task();
                }
                Task::none()
            }
            AppMessage::StopRecording => self.stop_recording_task(),
            AppMessage::RecordingStopped(res) => {
                self.close_native_done();
                match res {
                    Ok((temp_path, duration_secs)) => {
                        let close_old = self.close_all_windows_task();
                        let ext = temp_path
                            .extension()
                            .and_then(|e| e.to_str())
                            .unwrap_or("mp4");
                        let default_save_path = recorder::default_recording_save_path(ext);

                        if native_ui::should_use_native_gtk() {
                            if let Ok((handle, rx)) = native_ui::spawn_recording_done(
                                duration_secs,
                                ext,
                                &default_save_path,
                            ) {
                                let rx = Arc::new(tokio::sync::Mutex::new(rx));
                                self.native_done = Some(handle);
                                self.native_done_rx = Some(rx.clone());
                                self.phase = AppPhase::RecordingDone {
                                    temp_path,
                                    default_save_path,
                                    duration_secs,
                                    status: None,
                                    busy: false,
                                    using_native: true,
                                };
                                return Task::batch([close_old, listen_native_done(rx)]);
                            }
                        }

                        self.phase = AppPhase::RecordingDone {
                            temp_path,
                            default_save_path,
                            duration_secs,
                            status: None,
                            busy: false,
                            using_native: false,
                        };
                        let (id, open_task) = iced::window::open(iced::window::Settings {
                            size: Size::new(540.0, 210.0),
                            decorations: true,
                            resizable: false,
                            ..Default::default()
                        });
                        self.windows.insert(id, WindowInfo::RecordingDone);
                        Task::batch([close_old, open_task.discard()])
                    }
                    Err(err) => self.open_error_window(err),
                }
            }
            AppMessage::SaveRecordingDefault => self.save_recording_default_task(),
            AppMessage::SaveRecordingAs => self.save_recording_as_task(),
            AppMessage::SaveRecordingDone(res) => {
                let AppPhase::RecordingDone { temp_path, .. } = &self.phase else {
                    return Task::none();
                };
                match res {
                    Ok(Some(dest)) => {
                        if *temp_path != dest {
                            let _ = std::fs::remove_file(temp_path);
                        }
                        self.close_native_done();
                        let close_old = self.close_all_windows_task();
                        self.phase = AppPhase::Exiting;
                        Task::batch([
                            close_old,
                            Task::perform(open_saved_folder(dest), |()| AppMessage::FinishExit),
                        ])
                    }
                    Ok(None) => {
                        if let AppPhase::RecordingDone { busy, status, .. } = &mut self.phase {
                            *busy = false;
                            *status = None;
                        }
                        if let Some(done) = &self.native_done {
                            done.send_idle();
                        }
                        Task::none()
                    }
                    Err(err) => {
                        let msg = format!("Erro ao salvar: {err}");
                        if let AppPhase::RecordingDone { busy, status, .. } = &mut self.phase {
                            *busy = false;
                            *status = Some(msg.clone());
                        }
                        if let Some(done) = &self.native_done {
                            done.send_error(&msg);
                        }
                        Task::none()
                    }
                }
            }
            AppMessage::DiscardRecording => self.discard_recording_task(),
            AppMessage::FinishExit => iced::exit(),
        }
    }

    /// Cancela a gravação preparada durante a contagem regressiva e libera a sessão de portal antes de sair.
    /// Input: `&mut self` | Output: `Task<AppMessage>` com `AppMessage::FinishExit`
    fn cancel_prepared_recording_task(&mut self) -> Task<AppMessage> {
        let close_old = self.close_all_windows_task();
        self.phase = AppPhase::Exiting;
        let prepared = self.prepared_recording.take();
        Task::batch([
            close_old,
            Task::perform(
                async move {
                    if let Some(p) = prepared {
                        if let Some(rec) = p.0.lock().await.take() {
                            rec.cancel().await;
                        }
                    }
                },
                |()| AppMessage::FinishExit,
            ),
        ])
    }

    /// Abre a janela de controles de gravação (`RecordingBar`) via GTK4 nativo ou janela de sistema fallback.
    /// Input: `&mut self` | Output: `Task<AppMessage>` (ou `Task::none()` se já aberta)
    fn open_recording_bar_window(&mut self) -> Task<AppMessage> {
        let (elapsed_secs, paused, busy) = match self.phase {
            AppPhase::Recording {
                elapsed_secs,
                paused,
                busy,
                ..
            } => (elapsed_secs, paused, busy),
            _ => (0, false, false),
        };
        if native_ui::should_use_native_gtk() {
            if self.native_bar.is_some() {
                return Task::none();
            }
            if let Ok((handle, rx)) = native_ui::spawn_recording_bar(elapsed_secs, paused, busy) {
                let rx = Arc::new(tokio::sync::Mutex::new(rx));
                self.native_bar = Some(handle);
                self.native_bar_rx = Some(rx.clone());
                return listen_native_bar(rx);
            }
        }
        if self
            .windows
            .values()
            .any(|info| matches!(info, WindowInfo::RecordingBar))
        {
            return Task::none();
        }
        let (id, open_task) = iced::window::open(iced::window::Settings {
            size: Size::new(310.0, 52.0),
            decorations: true,
            resizable: false,
            level: iced::window::Level::AlwaysOnTop,
            ..Default::default()
        });
        self.windows.insert(id, WindowInfo::RecordingBar);
        open_task.discard()
    }

    /// Fecha a barra flutuante de gravação ativa (janela nativa GTK4 ou janela Iced fallback).
    /// Input: `&mut self` | Output: `Task<AppMessage>` fechando eventuais janelas Iced
    fn close_recording_bar(&mut self) -> Task<AppMessage> {
        if let Some(handle) = self.native_bar.take() {
            handle.close();
        }
        self.native_bar_rx = None;
        self.close_windows_where(|info| matches!(info, WindowInfo::RecordingBar))
    }

    /// Sincroniza cronômetro, estado de pausa e ocupação na barra nativa GTK4, quando ativa.
    /// Input: `&self` | Output: `()`
    fn sync_recording_bar(&self) {
        let Some(handle) = &self.native_bar else {
            return;
        };
        if let AppPhase::Recording {
            elapsed_secs,
            paused,
            busy,
            ..
        } = self.phase
        {
            handle.update(elapsed_secs, paused, busy);
        }
    }

    /// Fecha imediatamente o diálogo nativo `Gravação concluída` e limpa seus manipuladores.
    /// Input: `&mut self` | Output: `()`
    fn close_native_done(&mut self) {
        if let Some(handle) = self.native_done.take() {
            handle.send_close();
        }
        self.native_done_rx = None;
    }

    /// Salva a gravação no caminho padrão, abre a pasta de destino e encerra a interface sem tela secundária.
    /// Input: `&mut self` | Output: `Task<AppMessage>`
    fn save_recording_default_task(&mut self) -> Task<AppMessage> {
        let AppPhase::RecordingDone {
            temp_path,
            default_save_path,
            status,
            busy,
            ..
        } = &mut self.phase
        else {
            return Task::none();
        };
        if *busy {
            return Task::none();
        }
        match recorder::save_recording_to_path(temp_path, default_save_path) {
            Ok(()) => {
                let dest = default_save_path.clone();
                self.close_native_done();
                let close_old = self.close_all_windows_task();
                self.phase = AppPhase::Exiting;
                Task::batch([
                    close_old,
                    Task::perform(open_saved_folder(dest), |()| AppMessage::FinishExit),
                ])
            }
            Err(err) => {
                let msg = format!("Erro ao salvar: {err}");
                *status = Some(msg.clone());
                if let Some(done) = &self.native_done {
                    done.send_error(&msg);
                }
                Task::none()
            }
        }
    }

    /// Dispara o seletor nativo `Salvar como...` bloqueando ações concorrentes até a resposta do portal.
    /// Input: `&mut self` | Output: `Task<AppMessage>` com `AppMessage::SaveRecordingDone`
    fn save_recording_as_task(&mut self) -> Task<AppMessage> {
        let AppPhase::RecordingDone {
            temp_path,
            default_save_path,
            busy,
            ..
        } = &mut self.phase
        else {
            return Task::none();
        };
        if *busy {
            return Task::none();
        }
        *busy = true;
        let src = temp_path.clone();
        let default_dest = default_save_path.clone();
        Task::perform(
            save_recording_via_portal(src, default_dest),
            AppMessage::SaveRecordingDone,
        )
    }

    /// Remove a gravação temporária não salva, fecha o diálogo nativo e encerra o aplicativo.
    /// Input: `&mut self` | Output: `Task<AppMessage>` com `iced::exit()`
    fn discard_recording_task(&mut self) -> Task<AppMessage> {
        if let AppPhase::RecordingDone { temp_path, .. } = &self.phase {
            let _ = std::fs::remove_file(temp_path);
        }
        self.close_native_done();
        iced::exit()
    }

    /// Fecha o diálogo nativo de contagem regressiva antes da captura, quando estiver aberto.
    /// Input: `&mut self` | Output: `()`
    fn close_native_delay(&mut self) {
        if let Some(handle) = self.native_delay.take() {
            handle.close();
        }
    }

    /// Fecha a janela nativa do editor de anotações e limpa seus canais associados.
    /// Input: `&mut self` | Output: `()`
    fn close_native_editor(&mut self) {
        if let Some(handle) = self.native_editor.take() {
            handle.close();
        }
        self.native_editor_rx = None;
    }

    /// Fecha a janela nativa de histórico e limpa seus canais associados.
    /// Input: `&mut self` | Output: `()`
    fn close_native_history(&mut self) {
        if let Some(handle) = self.native_history.take() {
            handle.close();
        }
        self.native_history_rx = None;
    }

    /// Publica uma cópia explícita. No Linux um processo próprio passa a ser o único dono;
    /// nas demais plataformas a cópia é feita ao encerrar.
    /// Input: `job` | Output: `true` se a cópia foi assumida (ou enfileirada fora do Linux).
    fn publish_clipboard(&mut self, job: ClipboardJob) -> bool {
        #[cfg(target_os = "linux")]
        {
            let notify_path = (self.config.notify && !job.snip_path.as_os_str().is_empty())
                .then_some(job.snip_path.as_path());
            let offer_edit = self.config.notify && job.offer_memory_edit;
            match holder::spawn(&job.png_bytes, notify_path, offer_edit) {
                Ok(()) => true,
                Err(err) => {
                    error!(error = %err, "failed to copy the snip");
                    false
                }
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            self.pending_clipboard
                .lock()
                .map(|mut guard| *guard = Some(job))
                .is_ok()
        }
    }

    /// Grava a captura PNG no repositório local, agenda cópia na saída e atualiza clipboard em segundo plano.
    /// Input: `&mut self`, `png_bytes` (`Vec<u8>`) | Output: `true` se a cópia foi assumida
    fn copy_editor_png_task(&mut self, png_bytes: Vec<u8>) -> bool {
        // Em modo privado nada é gravado em disco: a notificação sai sem arquivo.
        let snip_path = if lx_snip_core::save_plan::history_write_allowed(true, self.private) {
            match self.store.save_png(&png_bytes) {
                Ok(path) => path,
                Err(err) => {
                    warn!(error = %err, "failed to save snip to local history; copying anyway");
                    PathBuf::new()
                }
            }
        } else {
            PathBuf::new()
        };
        #[cfg(not(target_os = "linux"))]
        {
            let now = png_bytes.clone();
            tokio::spawn(async move {
                if let Err(err) = AutoClipboardBackend::new().copy_png_and_hold(now).await {
                    warn!(error = %err, "background clipboard copy failed");
                }
            });
        }
        self.publish_clipboard(ClipboardJob {
            png_bytes,
            snip_path,
            offer_memory_edit: false,
        })
    }

    /// Abre o editor de anotações usando janela nativa GTK4/Libadwaita quando disponível ou fallback Iced.
    /// Input: `&mut self`, `editor` (`EditorState`) | Output: `Task<AppMessage>`
    fn open_editor_window(&mut self, editor: EditorState) -> Task<AppMessage> {
        self.close_native_editor();
        self.close_native_history();
        self.close_native_delay();
        let close_old = self.close_all_windows_task();

        if native_ui::should_use_native_gtk_editor() {
            let dark = editor.theme == UiTheme::Dark;
            if let Ok((handle, rx)) =
                native_ui::spawn_editor_window(&editor.base_rgba, editor.width, editor.height, dark)
            {
                handle.sync_scene(&editor.scene, editor.status_text.as_deref());
                let rx = Arc::new(tokio::sync::Mutex::new(rx));
                self.native_editor = Some(handle);
                self.native_editor_rx = Some(rx.clone());
                self.phase = AppPhase::Editor(editor);
                return Task::batch([close_old, listen_native_editor(rx)]);
            }
        }

        self.phase = AppPhase::Editor(editor);
        let (id, open_task) = iced::window::open(iced::window::Settings {
            size: Size::new(1100.0, 720.0),
            decorations: true,
            ..Default::default()
        });
        self.windows.insert(id, WindowInfo::Editor);
        Task::batch([close_old, open_task.discard()])
    }

    /// Abre a janela de histórico de capturas usando GTK4/Libadwaita nativo quando disponível ou fallback Iced.
    /// Input: `&mut self` | Output: `Task<AppMessage>`
    fn open_history_window(&mut self) -> Task<AppMessage> {
        self.close_native_editor();
        self.close_native_history();
        let close_old = self.close_all_windows_task();
        let history = HistoryState::new(self.store.clone());

        if native_ui::should_use_native_gtk() {
            if let Ok((handle, rx)) = native_ui::spawn_history_window() {
                sync_history_to_native(&handle, &self.store, None);
                let rx = Arc::new(tokio::sync::Mutex::new(rx));
                self.native_history = Some(handle);
                self.native_history_rx = Some(rx.clone());
                self.phase = AppPhase::History(history);
                return Task::batch([close_old, listen_native_history(rx)]);
            }
        }

        self.phase = AppPhase::History(history);
        let (id, open_task) = iced::window::open(iced::window::Settings {
            size: Size::new(720.0, 560.0),
            ..Default::default()
        });
        self.windows.insert(id, WindowInfo::History);
        Task::batch([close_old, open_task.discard()])
    }

    /// Abre os Ajustes em outro processo deste executável, sem fechar o editor atual.
    /// Input: `&mut self` | Output: `Task::none()`; se o processo filho não puder ser criado, o
    /// erro vai para o log e para a barra de status do editor (Iced e GTK).
    fn open_settings_process(&mut self) -> Task<AppMessage> {
        if let Err(err) = spawn_capture(&settings_command_args(self.private)) {
            warn!(error = %err, "não foi possível abrir os Ajustes");
            if let AppPhase::Editor(editor) = &mut self.phase {
                editor.status_text = Some(format!("Não foi possível abrir os Ajustes: {err}"));
                if let Some(handle) = &self.native_editor {
                    handle.sync_scene(&editor.scene, editor.status_text.as_deref());
                }
            }
        }
        Task::none()
    }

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

    /// Relê `config.toml` antes de salvar, para que Ajustes gravados em outra janela valham já.
    /// Input: `&mut self` | Output: a configuração saneada e relida (guardada em `self.config`), ou
    /// a configuração já carregada quando a leitura falha (com aviso no log).
    fn config_for_save(&mut self) -> AppConfig {
        match load_or_default() {
            Ok(fresh) => self.config = fresh.sanitized(),
            Err(err) => warn!(
                error = %err,
                "config.toml ilegível; salvando com as preferências carregadas"
            ),
        }
        self.config.clone()
    }

    /// Abre a janela Iced da tela inicial com a fase já em `AppPhase::Home`.
    /// Input: `&mut self` | Output: tarefa que fecha as janelas velhas e abre a nova janela.
    ///
    /// A fase não é alterada aqui: quem chama já pôs `AppCore::phase` em `AppPhase::Home`.
    fn open_home_window(&mut self) -> Task<AppMessage> {
        self.close_native_editor();
        self.close_native_history();
        let close_old = self.close_all_windows_task();
        let (id, open_task) = iced::window::open(iced::window::Settings {
            size: Size::new(720.0, 560.0),
            decorations: true,
            ..Default::default()
        });
        self.windows.insert(id, WindowInfo::Home);
        Task::batch([close_old, open_task.discard()])
    }

    /// Exibe uma mensagem de erro em janela nativa GTK4/Libadwaita ou fallback Iced com decorações do sistema.
    /// Input: `&mut self`, `err` (`String`) | Output: `Task<AppMessage>` encerrando após fechar o diálogo
    fn open_error_window(&mut self, err: String) -> Task<AppMessage> {
        self.close_native_editor();
        self.close_native_history();
        self.close_native_delay();
        let close_old = self.close_all_windows_task();
        if native_ui::should_use_native_gtk() {
            self.phase = AppPhase::Exiting;
            let show_task = Task::perform(
                async move {
                    let _ = tokio::task::spawn_blocking(move || native_ui::run_error_dialog(&err))
                        .await;
                },
                |()| AppMessage::FinishExit,
            );
            return Task::batch([close_old, show_task]);
        }
        self.phase = AppPhase::Error(err);
        let (id, open_task) = iced::window::open(iced::window::Settings {
            size: Size::new(560.0, 180.0),
            decorations: true,
            resizable: false,
            ..Default::default()
        });
        self.windows.insert(id, WindowInfo::Error);
        Task::batch([close_old, open_task.discard()])
    }

    /// Retorna se a interface Iced ativa deve usar paleta escura combinando tema do sistema e alternância do editor.
    /// Input: `&self` | Output: `bool` (`true` para modo escuro)
    fn current_dark_theme(&self) -> bool {
        if let AppPhase::Editor(editor) = &self.phase {
            editor.theme == UiTheme::Dark
        } else {
            self.system_dark
        }
    }

    /// Fecha todas as janelas registradas que satisfaçam o predicado `pred` e remove seus IDs do mapa.
    /// Input: `&mut self`, `pred` (`impl Fn(&WindowInfo) -> bool`) | Output: lote `Task<AppMessage>` de fechamento
    fn close_windows_where(&mut self, pred: impl Fn(&WindowInfo) -> bool) -> Task<AppMessage> {
        let ids: Vec<_> = self
            .windows
            .iter()
            .filter(|(_, info)| pred(info))
            .map(|(&id, _)| id)
            .collect();
        for id in &ids {
            self.windows.remove(id);
        }
        Task::batch(ids.into_iter().map(iced::window::close))
    }

    /// Sincroniza o estado visual da bandeja SNI com duração decorrida, pausa e visibilidade da barra flutuante.
    /// Input: `&self` | Output: `Task<AppMessage>` assíncrona atualizando o ícone da bandeja
    fn update_tray_task(&self) -> Task<AppMessage> {
        let Some(tray) = self.recording_tray.clone() else {
            return Task::none();
        };
        let AppPhase::Recording {
            elapsed_secs,
            paused,
            floating_bar_visible,
            ..
        } = self.phase
        else {
            return Task::none();
        };
        Task::future(async move {
            tray.update(elapsed_secs, paused, floating_bar_visible)
                .await;
        })
        .discard()
    }

    /// Alterna entre pausa e retomada da gravação ativa protegendo contra cliques concorrentes via flag `busy`.
    /// Input: `&mut self` | Output: `Task<AppMessage>` disparando `AppMessage::PauseToggled`
    fn toggle_pause_task(&mut self) -> Task<AppMessage> {
        let Some(shared) = self.active_recording.clone() else {
            return Task::none();
        };
        let target_paused = match &mut self.phase {
            AppPhase::Recording { paused, busy, .. } => {
                if *busy {
                    return Task::none();
                }
                *busy = true;
                !*paused
            }
            _ => return Task::none(),
        };
        self.sync_recording_bar();
        Task::perform(
            async move {
                let mut guard = shared.0.lock().await;
                let Some(rec) = guard.as_mut() else {
                    return Err("Recording is no longer active".to_string());
                };
                if target_paused {
                    rec.pause().await?;
                } else {
                    rec.resume().await?;
                }
                Ok(target_paused)
            },
            AppMessage::PauseToggled,
        )
    }

    /// Encerra a barra flutuante, desliga a bandeja de gravação e finaliza os segmentos GStreamer em andamento.
    /// Input: `&mut self` | Output: `Task<AppMessage>` disparando `AppMessage::RecordingStopped`
    fn stop_recording_task(&mut self) -> Task<AppMessage> {
        if let AppPhase::Recording { busy, .. } = &mut self.phase {
            *busy = true;
        }
        let tray = self.recording_tray.take();
        self.recording_tray_rx = None;
        let close_native_bar = self.close_recording_bar();
        let close_bars = Task::batch([
            close_native_bar,
            self.close_windows_where(|info| matches!(info, WindowInfo::RecordingToast)),
        ]);
        let Some(shared) = self.active_recording.take() else {
            if let Some(handle) = tray {
                return Task::batch([
                    close_bars,
                    Task::future(async move {
                        handle.shutdown().await;
                    })
                    .discard(),
                    iced::exit(),
                ]);
            }
            return iced::exit();
        };
        let stop_task = Task::perform(
            async move {
                if let Some(handle) = tray {
                    handle.shutdown().await;
                }
                let mut guard = shared.0.lock().await;
                let Some(rec) = guard.take() else {
                    return Err("Recording already stopped".to_string());
                };
                drop(guard);
                rec.stop().await
            },
            AppMessage::RecordingStopped,
        );
        Task::batch([close_bars, stop_task])
    }

    /// Começa uma tentativa congelada pelo coordenador.
    /// Input: `delay_secs` da contagem | Output: tarefas dos efeitos iniciais.
    fn begin_capture(&mut self, delay_secs: u8) -> Task<AppMessage> {
        self.frame = None;
        self.pending_selection = None;
        self.counted = false;
        self.phase = AppPhase::Capturing;
        self.dispatch(CaptureEvent::Start(CaptureRequest {
            timing: EffectiveTiming::Frozen,
            delay_secs,
            // Janela com atraso no Wayland: a escolha no portal vem antes da contagem.
            needs_authorization: self.is_wayland
                && self.mode == CaptureMode::Window
                && delay_secs > 0,
            direct: self.mode == CaptureMode::Fullscreen,
        }))
    }

    /// Inicia outra captura a partir do editor, sem fechá-lo se já houver captura em outro processo.
    /// Input: nenhum | Output: tarefas da nova tentativa, ou nenhuma com aviso no editor.
    fn new_capture(&mut self) -> Task<AppMessage> {
        if self.capture_lock.is_none() {
            self.capture_lock = try_capture_lock();
        }
        if self.capture_lock.is_none() {
            if let AppPhase::Editor(editor) = &mut self.phase {
                editor.status_text = Some("Another capture is active".to_string());
                if let Some(handle) = &self.native_editor {
                    handle.sync_scene(&editor.scene, editor.status_text.as_deref());
                }
            }
            return Task::none();
        }
        self.close_native_editor();
        let close_old = self.close_all_windows_task();
        // Sem seletor, o atraso conta agora; com seletor, depois da seleção.
        let no_overlay = self.mode == CaptureMode::Fullscreen
            || (self.mode == CaptureMode::Window && self.is_wayland);
        let delay = if no_overlay { self.selection_delay } else { 0 };
        Task::batch([close_old, self.begin_capture(delay)])
    }

    /// Aplica um evento ao coordenador no runner padrão.
    /// Input: `CaptureEvent` | Output: tarefas dos efeitos pedidos.
    fn dispatch(&mut self, event: CaptureEvent) -> Task<AppMessage> {
        self.dispatch_with(event, self.uses_layershell)
    }

    /// Aplica um evento ao coordenador e executa em ordem os efeitos pedidos.
    /// Input: `CaptureEvent` e se o runner é layer-shell | Output: lote com as tarefas dos efeitos.
    fn dispatch_with(&mut self, event: CaptureEvent, use_layershell: bool) -> Task<AppMessage> {
        let effects = self.coordinator.reduce(event);
        let tasks: Vec<_> = effects
            .into_iter()
            .map(|effect| self.run_effect(effect, use_layershell))
            .collect();
        Task::batch(tasks)
    }

    /// Executa um efeito do coordenador sobre janelas, fonte, trava e entrega.
    /// Input: `CaptureEffect` e se o runner é layer-shell | Output: tarefa resultante.
    fn run_effect(&mut self, effect: CaptureEffect, use_layershell: bool) -> Task<AppMessage> {
        match effect {
            CaptureEffect::Prepare(attempt) => {
                if self.capture_lock.is_none() {
                    self.capture_lock = try_capture_lock();
                }
                let event = if self.capture_lock.is_some() {
                    CaptureEvent::HostReady(attempt)
                } else {
                    CaptureEvent::Failed {
                        attempt,
                        failure: CaptureFailure::Backend("another capture is active".to_string()),
                    }
                };
                self.dispatch_with(event, use_layershell)
            }
            CaptureEffect::StartCountdown { secs, .. } => self.start_countdown(secs),
            CaptureEffect::Acquire(attempt) => {
                self.phase = AppPhase::Capturing;
                self.close_native_delay();
                let close_old = self.close_all_windows_task();
                Task::batch([close_old, self.acquire_task(attempt)])
            }
            CaptureEffect::ShowOverlay(attempt) => self.show_overlay(attempt, use_layershell),
            CaptureEffect::RetireAll(_) => {
                self.close_native_delay();
                self.close_all_windows_task()
            }
            CaptureEffect::Release(_) => {
                self.capture_lock = None;
                // Uma sessão de janela não usada encerra junto com a conexão ao sair.
                #[cfg(target_os = "linux")]
                {
                    self.window_session = None;
                }
                Task::none()
            }
            CaptureEffect::Deliver { attempt, selection } => {
                let cropped = self
                    .frame
                    .take()
                    .ok_or_else(|| "no frozen frame".to_string())
                    .and_then(|frame| overlay::crop_selection(&frame.image, &selection));
                let task = match cropped {
                    Ok((rgba, width, height)) => self.handle_captured_rgba(rgba, width, height),
                    Err(err) => self.open_error_window(err),
                };
                let done = self.dispatch_with(CaptureEvent::Delivered(attempt), use_layershell);
                Task::batch([task, done])
            }
            CaptureEffect::ReportFailure { failure, .. } => {
                self.frame = None;
                match failure {
                    CaptureFailure::Cancelled => iced::exit(),
                    CaptureFailure::Backend(message) => self.open_error_window(message),
                    other => self.open_error_window(other.to_string()),
                }
            }
            CaptureEffect::Authorize(attempt) => self.authorize(attempt, use_layershell),
        }
    }

    /// Abre a escolha de janela do sistema antes da contagem.
    /// Input: tentativa e se o runner é layer-shell | Output: tarefa que devolve a sessão.
    fn authorize(&mut self, attempt: AttemptId, use_layershell: bool) -> Task<AppMessage> {
        #[cfg(target_os = "linux")]
        {
            let _ = use_layershell;
            Task::perform(
                async {
                    open_window_session()
                        .await
                        .map(|session| {
                            SharedWindowSession(Arc::new(std::sync::Mutex::new(Some(session))))
                        })
                        .map_err(|e| e.to_string())
                },
                move |res| AppMessage::WindowAuthorized(attempt, res),
            )
        }
        #[cfg(not(target_os = "linux"))]
        self.dispatch_with(CaptureEvent::SourceReady(attempt), use_layershell)
    }

    /// Lê o quadro da janela já escolhida ou da tela, esperando o diálogo de contagem sumir.
    /// Input: tentativa | Output: tarefa que emite `CaptureReady`.
    fn acquire_task(&mut self, attempt: AttemptId) -> Task<AppMessage> {
        #[cfg(target_os = "linux")]
        let session = self
            .window_session
            .take()
            .and_then(|shared| shared.0.lock().ok().and_then(|mut slot| slot.take()));
        // Depois de uma contagem, a animação de fechamento do diálogo não pode entrar no quadro.
        let wait = Duration::from_millis(if self.counted { 300 } else { 0 });
        #[cfg(target_os = "linux")]
        if let Some(session) = session {
            return Task::perform(
                async move {
                    tokio::time::sleep(wait).await;
                    capture_window_session(session)
                        .await
                        .map(|image| (image, false, Vec::new(), None))
                        .map_err(|e| e.to_string())
                },
                move |res| AppMessage::CaptureReady(attempt, res),
            );
        }
        let (mode, is_wayland) = (self.mode, self.is_wayland);
        if wait.is_zero() {
            return start_capture_task(mode, is_wayland, attempt);
        }
        // O temporizador nasce dentro do futuro, já no contexto do `tokio`.
        Task::perform(async move { tokio::time::sleep(wait).await }, |()| ())
            .then(move |()| start_capture_task(mode, is_wayland, attempt))
    }

    /// Mostra a contagem regressiva no diálogo nativo ou em janela própria.
    /// Input: segundos | Output: tarefas do diálogo e do primeiro tique.
    fn start_countdown(&mut self, secs: u8) -> Task<AppMessage> {
        self.counted = true;
        self.phase = AppPhase::DelayPill {
            remaining_secs: secs,
            using_native: false,
        };
        if native_ui::should_use_native_gtk() {
            if let Ok((handle, rx)) = native_ui::spawn_delay_dialog(secs) {
                if let AppPhase::DelayPill { using_native, .. } = &mut self.phase {
                    *using_native = true;
                }
                self.native_delay = Some(handle);
                return Task::batch([schedule_delay_tick(), listen_native_delay(rx)]);
            }
        }
        let (id, open_task) = iced::window::open(iced::window::Settings {
            size: Size::new(280.0, 68.0),
            decorations: true,
            resizable: false,
            level: iced::window::Level::AlwaysOnTop,
            ..Default::default()
        });
        self.windows.insert(id, WindowInfo::DelayPill);
        Task::batch([open_task.discard(), schedule_delay_tick()])
    }

    /// Abre o seletor sobre o quadro congelado; sem escolha de janela no seletor, confirma tudo.
    /// Input: tentativa e se o runner é layer-shell | Output: tarefas das janelas ou da entrega.
    fn show_overlay(&mut self, attempt: AttemptId, use_layershell: bool) -> Task<AppMessage> {
        // A área já foi escolhida antes da contagem: aplica sem reabrir o seletor.
        if let Some(selection) = self.pending_selection.take() {
            return self.dispatch_with(
                CaptureEvent::Confirmed {
                    attempt,
                    selection,
                    surfaces: Vec::new(),
                },
                use_layershell,
            );
        }
        let Some(frame) = &self.frame else {
            return Task::none();
        };
        // Tela inteira, e janela já escolhida no sistema, não têm o que selecionar.
        if self.mode == CaptureMode::Fullscreen
            || (self.mode == CaptureMode::Window && !frame.supports_window)
        {
            return self.dispatch_with(
                CaptureEvent::Confirmed {
                    attempt,
                    selection: Selection::Full,
                    surfaces: Vec::new(),
                },
                use_layershell,
            );
        }
        self.outputs = frame.image.outputs.clone();
        let overlay = OverlayState::new(
            frame.image.clone(),
            self.mode,
            self.selection_delay,
            frame.supports_window,
            frame.windows.clone(),
        )
        .with_dark_theme(self.system_dark)
        .with_dim_alpha(self.config.overlay_alpha());
        self.phase = AppPhase::Overlay(overlay);
        if use_layershell {
            // A superfície layer-shell é aberta por `LayerShellApp::update`.
            Task::none()
        } else {
            self.open_iced_overlay_windows()
        }
    }

    /// Libera a trava de captura, aplica políticas independentes de histórico/auto-cópia da captura original e abre o editor.
    /// Input: `&mut self`, `rgba` (`Vec<u8>`), `width` (`u32`), `height` (`u32`) | Output: `Task<AppMessage>` transicionando para `AppPhase::Editor`
    fn handle_captured_rgba(&mut self, rgba: Vec<u8>, width: u32, height: u32) -> Task<AppMessage> {
        // Também chamado pela seleção ao vivo, que não passa pelo coordenador.
        self.capture_lock = None;
        let plan = delivery_plan(self.origin, self.after, &self.config, self.private);
        // Sem editor, a cópia precisa ter sido enfileirada; senão o editor abre.
        let mut queued = false;
        if plan.copy || plan.history {
            match encode_rgba(&rgba, width, height, ExportFormat::Png) {
                Ok(png_bytes) => {
                    let snip_path = if plan.history {
                        match self.store.save_png(&png_bytes) {
                            Ok(path) => path,
                            Err(err) => {
                                warn!(error = %err, "failed to save original snip to local history; copying anyway");
                                PathBuf::new()
                            }
                        }
                    } else {
                        PathBuf::new()
                    };
                    if plan.copy {
                        queued = self.publish_clipboard(ClipboardJob {
                            png_bytes,
                            snip_path,
                            offer_memory_edit: !plan.edit && !plan.history,
                        });
                    }
                }
                Err(err) => {
                    error!(error = %err, "failed to encode captured PNG");
                }
            }
        }
        if queued && !plan.edit {
            // A cópia é mantida depois que a interface encerra.
            return iced::exit();
        }
        self.open_editor_window(
            EditorState::new(rgba, width, height).with_theme(UiTheme::from_dark(self.system_dark)),
        )
    }

    /// Abre uma janela em tela cheia do overlay por monitor detectado (ou uma única janela padrão se não houver geometria).
    /// Input: `&mut self` | Output: lote `Task<AppMessage>` de criação e transição em tela cheia
    fn open_iced_overlay_windows(&mut self) -> Task<AppMessage> {
        let mut tasks = Vec::new();
        if self.outputs.is_empty() {
            let (id, open_task) = iced::window::open(iced::window::Settings {
                decorations: false,
                level: iced::window::Level::AlwaysOnTop,
                ..Default::default()
            });
            self.windows.insert(id, WindowInfo::Overlay(None));
            tasks.push(open_task.discard());
            tasks.push(iced::window::change_mode(
                id,
                iced::window::Mode::Fullscreen,
            ));
        } else {
            for out in &self.outputs {
                #[cfg(target_os = "windows")]
                let (win_x, win_y, win_w, win_h) = {
                    let (vx, vy) = capture_windows::virtual_desktop_origin();
                    let scale = if out.scale_factor > 0.0 {
                        out.scale_factor as f32
                    } else {
                        1.0
                    };
                    (
                        (vx + out.x) as f32 / scale,
                        (vy + out.y) as f32 / scale,
                        (out.width as f32) / scale,
                        (out.height as f32) / scale,
                    )
                };
                #[cfg(not(target_os = "windows"))]
                let (win_x, win_y, win_w, win_h) = (
                    out.x as f32,
                    out.y as f32,
                    out.width as f32,
                    out.height as f32,
                );
                let (id, open_task) = iced::window::open(iced::window::Settings {
                    position: iced::window::Position::Specific(iced::Point::new(win_x, win_y)),
                    size: Size::new(win_w, win_h),
                    decorations: false,
                    resizable: false,
                    level: iced::window::Level::AlwaysOnTop,
                    ..Default::default()
                });
                self.windows.insert(
                    id,
                    WindowInfo::Overlay(Some(OutputGeometryKey {
                        name: out.name.clone(),
                    })),
                );
                tasks.push(open_task.discard());
                tasks.push(iced::window::change_mode(
                    id,
                    iced::window::Mode::Fullscreen,
                ));
            }
        }
        Task::batch(tasks)
    }

    /// Solicita o fechamento de todas as janelas atualmente rastreadas pelo `AppCore`.
    /// Input: `&mut self` | Output: lote `Task<AppMessage>` com os comandos `window::close`
    fn close_all_windows_task(&mut self) -> Task<AppMessage> {
        let ids: Vec<_> = self.windows.keys().copied().collect();
        self.windows.clear();
        Task::batch(ids.into_iter().map(iced::window::close))
    }

    /// Renderiza a interface correspondente ao `WindowInfo` e à fase corrente em `AppPhase` para a janela informada.
    /// Input: `&self`, `id` (`iced::window::Id`) | Output: `Element<'_, AppMessage>`
    fn view_core(&self, id: iced::window::Id) -> Element<'_, AppMessage> {
        match &self.phase {
            AppPhase::DelayPill { remaining_secs, .. } => {
                let pill = row![
                    text(format!("Snipping in {remaining_secs}s...")).size(15),
                    button(text("Cancel").size(13))
                        .padding([4, 10])
                        .on_press(AppMessage::Cancel),
                ]
                .spacing(12)
                .align_y(Alignment::Center);
                container(pill)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
                    .into()
            }
            AppPhase::Capturing => container(text("Capturing screen...").size(14))
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .into(),
            AppPhase::Overlay(overlay) => {
                let out = match self.windows.get(&id) {
                    Some(WindowInfo::Overlay(Some(key))) => {
                        self.outputs.iter().find(|o| o.name == key.name)
                    }
                    _ => None,
                };
                overlay.view(out).map(AppMessage::Overlay)
            }
            AppPhase::StartingRecording => container(text("Starting recording...").size(14))
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .into(),
            AppPhase::RecordingCountdown { remaining_secs } => {
                let dot = container(text(" ").size(8))
                    .width(Length::Fixed(10.0))
                    .height(Length::Fixed(10.0))
                    .style(|_theme| container::Style {
                        background: Some(iced::Background::Color(iced::Color::from_rgb8(
                            239, 68, 68,
                        ))),
                        border: iced::Border {
                            radius: 5.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    });
                let title_row = row![
                    dot,
                    text(format!("Iniciando a gravação em {remaining_secs} s")).size(15),
                ]
                .spacing(10)
                .align_y(Alignment::Center);
                let hint = text(
                    "Barra superior: clique do meio pausa • duplo clique para • clique abre o menu",
                )
                .size(12);
                let content = Column::new()
                    .spacing(6)
                    .align_x(Alignment::Center)
                    .push(title_row)
                    .push(hint);
                container(content)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
                    .padding([10, 16])
                    .into()
            }
            AppPhase::Recording {
                elapsed_secs,
                paused,
                busy,
                ..
            } => {
                let mins = elapsed_secs / 60;
                let secs = elapsed_secs % 60;
                let dot_color = if *paused {
                    iced::Color::from_rgb8(245, 158, 11)
                } else {
                    iced::Color::from_rgb8(220, 38, 38)
                };
                let dot = container(text(" ").size(8))
                    .width(Length::Fixed(10.0))
                    .height(Length::Fixed(10.0))
                    .style(move |_theme| container::Style {
                        background: Some(iced::Background::Color(dot_color)),
                        border: iced::Border {
                            radius: 5.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    });

                let timer = row![dot, text(format!("{mins:02}:{secs:02}")).size(15)]
                    .spacing(8)
                    .align_y(Alignment::Center);

                let (pause_icon, pause_label) = if *paused {
                    (icons::ICON_PLAY, "Retomar")
                } else {
                    (icons::ICON_PAUSE, "Pausar")
                };
                let mut pause_btn = button(
                    row![
                        icons::icon(pause_icon, 14.0, iced::Color::WHITE),
                        text(pause_label).size(13),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([6, 12])
                .style(|_theme, status| {
                    let bg = match status {
                        button::Status::Hovered => iced::Color::from_rgb8(72, 72, 82),
                        button::Status::Pressed => iced::Color::from_rgb8(86, 86, 98),
                        _ => iced::Color::from_rgb8(54, 54, 62),
                    };
                    button::Style {
                        background: Some(iced::Background::Color(bg)),
                        text_color: iced::Color::WHITE,
                        border: iced::Border {
                            radius: 6.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                });
                if !*busy {
                    pause_btn = pause_btn.on_press(AppMessage::TogglePauseRecording);
                }

                let mut stop_btn = button(
                    row![
                        icons::icon(icons::ICON_STOP, 14.0, iced::Color::WHITE),
                        text("Parar").size(13),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([6, 12])
                .style(|_theme, status| {
                    let bg = match status {
                        button::Status::Hovered => iced::Color::from_rgb8(185, 28, 28),
                        button::Status::Pressed => iced::Color::from_rgb8(153, 27, 27),
                        _ => iced::Color::from_rgb8(220, 38, 38),
                    };
                    button::Style {
                        background: Some(iced::Background::Color(bg)),
                        text_color: iced::Color::WHITE,
                        border: iced::Border {
                            radius: 6.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                });
                if !*busy {
                    stop_btn = stop_btn.on_press(AppMessage::StopRecording);
                }

                let bar = row![timer, pause_btn, stop_btn]
                    .spacing(10)
                    .align_y(Alignment::Center);

                container(bar)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill)
                    .padding([6, 12])
                    .into()
            }
            AppPhase::RecordingDone {
                temp_path,
                default_save_path,
                duration_secs,
                status,
                busy,
                ..
            } => {
                let mins = duration_secs / 60;
                let secs = duration_secs % 60;
                let ext = temp_path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("mp4")
                    .to_ascii_uppercase();
                let mut col = Column::new()
                    .push(text("Gravação concluída").size(18))
                    .push(text(format!("Duração: {mins:02}:{secs:02}  |  Formato: {ext}")).size(13))
                    .push(text(format!("Destino padrão: {}", default_save_path.display())).size(12))
                    .width(Length::Fill)
                    .spacing(10);

                if let Some(st) = status {
                    col = col.push(text(st).size(12));
                }

                let mut save_btn =
                    button(text("Salvar").size(13))
                        .padding([6, 14])
                        .style(|_theme, status| {
                            let bg = match status {
                                button::Status::Hovered => iced::Color::from_rgb8(0, 90, 170),
                                button::Status::Pressed => iced::Color::from_rgb8(0, 76, 145),
                                _ => iced::Color::from_rgb8(0, 103, 192),
                            };
                            button::Style {
                                background: Some(iced::Background::Color(bg)),
                                text_color: iced::Color::WHITE,
                                border: iced::Border {
                                    radius: 6.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            }
                        });
                let mut save_as_btn = button(text("Salvar como...").size(13)).padding([6, 14]);
                let mut discard_btn =
                    button(text("Descartar").size(13))
                        .padding([6, 14])
                        .style(|_theme, status| {
                            let bg = match status {
                                button::Status::Hovered => iced::Color::from_rgb8(185, 28, 28),
                                button::Status::Pressed => iced::Color::from_rgb8(153, 27, 27),
                                _ => iced::Color::from_rgb8(220, 38, 38),
                            };
                            button::Style {
                                background: Some(iced::Background::Color(bg)),
                                text_color: iced::Color::WHITE,
                                border: iced::Border {
                                    radius: 6.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            }
                        });
                if !*busy {
                    save_btn = save_btn.on_press(AppMessage::SaveRecordingDefault);
                    save_as_btn = save_as_btn.on_press(AppMessage::SaveRecordingAs);
                    discard_btn = discard_btn.on_press(AppMessage::DiscardRecording);
                }
                let actions = container(row![discard_btn, save_as_btn, save_btn].spacing(10))
                    .width(Length::Fill)
                    .center_x(Length::Fill);
                col = col.push(actions);
                container(col)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .padding(24)
                    .into()
            }
            AppPhase::Exiting => container(text("").size(12))
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
            AppPhase::Editor(editor) => editor.view().map(AppMessage::Editor),
            AppPhase::History(history) => history.view().map(AppMessage::History),
            AppPhase::Home(screen) => screen.view().map(AppMessage::Home),
            AppPhase::Error(err) => container(
                Column::new()
                    .push(text(format!("Error: {err}")).size(14))
                    .push(
                        container(
                            button(text("Close"))
                                .padding([6, 16])
                                .on_press(AppMessage::Cancel),
                        )
                        .width(Length::Fill)
                        .center_x(Length::Fill),
                    )
                    .width(Length::Fill)
                    .spacing(12),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(24)
            .into(),
        }
    }
}

/// Agenda o próximo pulso de 1 segundo da contagem regressiva antes da captura (`DelayTick`).
/// Input: nenhum | Output: `Task<AppMessage>`
fn schedule_delay_tick() -> Task<AppMessage> {
    Task::perform(
        async {
            tokio::time::sleep(Duration::from_secs(1)).await;
        },
        |()| AppMessage::DelayTick,
    )
}

/// Agenda o pulso de 1 segundo para atualizar o cronômetro da gravação ativa (`RecordingTick`).
/// Input: nenhum | Output: `Task<AppMessage>`
fn schedule_recording_tick() -> Task<AppMessage> {
    Task::perform(
        async {
            tokio::time::sleep(Duration::from_secs(1)).await;
        },
        |()| AppMessage::RecordingTick,
    )
}

/// Agenda o próximo passo da contagem regressiva pré-gravação no fallback Iced (`RecordingCountdownTick`).
/// Input: `delay_ms` (`u64`) em milissegundos | Output: `Task<AppMessage>`
fn schedule_recording_countdown_tick(delay_ms: u64) -> Task<AppMessage> {
    Task::perform(
        async move {
            tokio::time::sleep(Duration::from_millis(delay_ms)).await;
        },
        |()| AppMessage::RecordingCountdownTick,
    )
}

/// Inicia a gravação preparada e registra o indicador de status na barra superior do sistema.
/// Input: `prepared` (`SharedPreparedRecording`) | Output: `Result<RecordingSessionBundle, String>`
async fn start_prepared_recording_bundle(
    prepared: SharedPreparedRecording,
) -> Result<RecordingSessionBundle, String> {
    let rec_opt = prepared.0.lock().await.take();
    let Some(rec_prep) = rec_opt else {
        return Err("Recording preparation was cancelled".to_string());
    };
    let rec = rec_prep.start().await?;
    let (tray, tray_rx) = match tray::spawn_recording_tray().await {
        Ok((handle, rx)) => (Some(handle), Some(Arc::new(tokio::sync::Mutex::new(rx)))),
        Err(err) => {
            warn!(error = %err, "recording top-bar tray unavailable; falling back to floating bar");
            (None, None)
        }
    };
    Ok(RecordingSessionBundle {
        recording: SharedRecording(Arc::new(tokio::sync::Mutex::new(Some(rec)))),
        tray,
        tray_rx,
    })
}

/// Constrói o tema `iced::Theme` customizado alinhado ao esquema escuro ou claro Adwaita do sistema.
/// Input: `dark` (`bool`) | Output: instância de `iced::Theme`
fn system_iced_theme(dark: bool) -> iced::Theme {
    let palette = if dark {
        iced::theme::Palette {
            background: iced::Color::from_rgb8(36, 36, 36),
            text: iced::Color::WHITE,
            primary: iced::Color::from_rgb8(53, 132, 228),
            success: iced::Color::from_rgb8(46, 194, 126),
            danger: iced::Color::from_rgb8(224, 27, 36),
        }
    } else {
        iced::theme::Palette {
            background: iced::Color::from_rgb8(250, 250, 250),
            text: iced::Color::from_rgb8(46, 46, 46),
            primary: iced::Color::from_rgb8(53, 132, 228),
            success: iced::Color::from_rgb8(38, 162, 105),
            danger: iced::Color::from_rgb8(192, 28, 40),
        }
    };
    iced::Theme::custom("System".to_string(), palette)
}

/// Abre a pasta que contém `saved_file` no gerenciador de arquivos do sistema via portal `OpenDirectory` ou fallback `xdg-open`.
/// Input: `saved_file` (`PathBuf`) | Output: `()`
#[cfg(target_os = "linux")]
async fn open_saved_folder(saved_file: PathBuf) {
    let opened_via_portal = match std::fs::File::open(&saved_file) {
        Ok(file) => match ashpd::desktop::open_uri::OpenDirectoryRequest::default()
            .send(&file.as_fd())
            .await
        {
            Ok(req) => req.response().is_ok(),
            Err(err) => {
                warn!(error = %err, "portal OpenDirectory failed; trying xdg-open");
                false
            }
        },
        Err(err) => {
            warn!(error = %err, path = %saved_file.display(), "failed to open saved file for portal");
            false
        }
    };

    if !opened_via_portal {
        let dir = saved_file.parent().unwrap_or(&saved_file);
        if let Err(err) = std::process::Command::new("xdg-open").arg(dir).spawn() {
            warn!(error = %err, dir = %dir.display(), "xdg-open fallback failed");
        }
    }
}

/// Abre o Windows Explorer selecionando o arquivo de vídeo recém-salvo.
/// Input: `saved_file` (`PathBuf`) | Output: `()`.
#[cfg(target_os = "windows")]
async fn open_saved_folder(saved_file: PathBuf) {
    let arg = format!("/select,{}", saved_file.display());
    if let Err(err) = std::process::Command::new("explorer.exe").arg(arg).spawn() {
        warn!(error = %err, path = %saved_file.display(), "explorer.exe /select failed");
    }
}

/// Fallback neutro de abertura de pasta fora do Linux e Windows.
/// Input: `_saved_file` (`PathBuf`) | Output: `()`.
#[cfg(all(not(target_os = "linux"), not(target_os = "windows")))]
async fn open_saved_folder(_saved_file: PathBuf) {}

/// Aguarda o próximo comando emitido pelo ícone SNI na bandeja do sistema e encaminha para o loop principal.
/// Input: `rx` (`Arc<Mutex<UnboundedReceiver<TrayRecordingCmd>>>`) | Output: `Task<AppMessage>`
fn listen_tray_cmd(
    rx: Arc<tokio::sync::Mutex<tokio::sync::mpsc::UnboundedReceiver<TrayRecordingCmd>>>,
) -> Task<AppMessage> {
    Task::perform(
        async move {
            let mut guard = rx.lock().await;
            guard.recv().await
        },
        AppMessage::TrayRecordingEvent,
    )
}

/// Aguarda o próximo evento de controle emitido pela janela nativa GTK4 da barra de gravação.
/// Input: `rx` (`Arc<Mutex<UnboundedReceiver<NativeBarEvent>>>`) | Output: `Task<AppMessage>`
fn listen_native_bar(
    rx: Arc<tokio::sync::Mutex<tokio::sync::mpsc::UnboundedReceiver<native_ui::NativeBarEvent>>>,
) -> Task<AppMessage> {
    Task::perform(
        async move {
            let mut guard = rx.lock().await;
            guard.recv().await
        },
        AppMessage::NativeBarEvent,
    )
}

/// Aguarda o próximo evento de ação emitido pelo diálogo nativo GTK4 `Gravação concluída`.
/// Input: `rx` (`Arc<Mutex<UnboundedReceiver<NativeDoneEvent>>>`) | Output: `Task<AppMessage>`
fn listen_native_done(
    rx: Arc<tokio::sync::Mutex<tokio::sync::mpsc::UnboundedReceiver<native_ui::NativeDoneEvent>>>,
) -> Task<AppMessage> {
    Task::perform(
        async move {
            let mut guard = rx.lock().await;
            guard.recv().await
        },
        AppMessage::NativeDoneEvent,
    )
}

/// Aguarda o sinal de cancelamento emitido pelo diálogo nativo GTK4 de atraso antes da captura.
/// Input: `rx` (`tokio::sync::mpsc::UnboundedReceiver<()>`) | Output: `Task<AppMessage>` com `NativeDelayCancelled`
fn listen_native_delay(mut rx: tokio::sync::mpsc::UnboundedReceiver<()>) -> Task<AppMessage> {
    Task::perform(
        async move {
            let _ = rx.recv().await;
        },
        |()| AppMessage::NativeDelayCancelled,
    )
}

/// Aguarda o próximo evento de desenho ou ação emitido pela janela nativa GTK4 do editor.
/// Input: `rx` (`Arc<Mutex<UnboundedReceiver<NativeEditorEvent>>>`) | Output: `Task<AppMessage>`
fn listen_native_editor(
    rx: Arc<tokio::sync::Mutex<tokio::sync::mpsc::UnboundedReceiver<native_ui::NativeEditorEvent>>>,
) -> Task<AppMessage> {
    Task::perform(
        async move {
            let mut guard = rx.lock().await;
            guard.recv().await
        },
        AppMessage::NativeEditorEvent,
    )
}

/// Aguarda o próximo evento de interação emitido pela janela nativa GTK4 de histórico.
/// Input: `rx` (`Arc<Mutex<UnboundedReceiver<NativeHistoryEvent>>>`) | Output: `Task<AppMessage>`
fn listen_native_history(
    rx: Arc<
        tokio::sync::Mutex<tokio::sync::mpsc::UnboundedReceiver<native_ui::NativeHistoryEvent>>,
    >,
) -> Task<AppMessage> {
    Task::perform(
        async move {
            let mut guard = rx.lock().await;
            guard.recv().await
        },
        AppMessage::NativeHistoryEvent,
    )
}

/// Lê as capturas armazenadas em `store` e envia a listagem atualizada para a janela nativa de histórico.
/// Input: `handle` (`&NativeHistoryHandle`), `store` (`&SnipStore`), `error_override` (`Option<&str>`) | Output: `()`
fn sync_history_to_native(
    handle: &native_ui::NativeHistoryHandle,
    store: &SnipStore,
    error_override: Option<&str>,
) {
    match store.list() {
        Ok(entries) => handle.sync_items(&entries, error_override),
        Err(err) => {
            let msg = format!("Failed to load snips: {err}");
            handle.sync_items(&[], Some(error_override.unwrap_or(&msg)));
        }
    }
}

/// Abre o diálogo nativo `SaveFileRequest` do portal XDG para copiar o vídeo gravado ao destino escolhido pelo usuário.
/// Input: `src_path` (`PathBuf`), `default_dest` (`PathBuf`) | Output: `Result<Option<PathBuf>, String>`
#[cfg(target_os = "linux")]
async fn save_recording_via_portal(
    src_path: PathBuf,
    default_dest: PathBuf,
) -> Result<Option<PathBuf>, String> {
    let default_name = default_dest
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("gravacao.mp4")
        .to_string();
    let build_base = || {
        ashpd::desktop::file_chooser::SaveFileRequest::default()
            .title("Salvar gravação de tela")
            .current_name(default_name.as_str())
    };
    let req = if let Some(parent) = default_dest.parent() {
        let _ = std::fs::create_dir_all(parent);
        build_base()
            .current_folder(parent)
            .unwrap_or_else(|_| build_base())
    } else {
        build_base()
    };
    let request = req
        .send()
        .await
        .map_err(|e| format!("file chooser failed: {e}"))?;
    let resp = match request.response() {
        Ok(r) => r,
        Err(ashpd::Error::Response(ashpd::desktop::ResponseError::Cancelled)) => return Ok(None),
        Err(e) => return Err(format!("file chooser response failed: {e}")),
    };
    let Some(uri) = resp.uris().first() else {
        return Ok(None);
    };
    let dest = uri
        .to_file_path()
        .map_err(|()| format!("non-file URI returned: {uri}"))?;
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create save directory: {e}"))?;
    }
    std::fs::copy(&src_path, &dest).map_err(|e| format!("failed to copy recording: {e}"))?;
    Ok(Some(dest))
}

/// Abre o diálogo nativo `GetSaveFileNameW` no Windows 11 para copiar o vídeo MP4 gravado ao destino escolhido.
/// Input: `src_path` (`PathBuf`), `default_dest` (`PathBuf`) | Output: `Result<Option<PathBuf>, String>`.
#[cfg(target_os = "windows")]
async fn save_recording_via_portal(
    src_path: PathBuf,
    default_dest: PathBuf,
) -> Result<Option<PathBuf>, String> {
    tokio::task::spawn_blocking(move || -> Result<Option<PathBuf>, String> {
        use windows::core::{HSTRING, PCWSTR, PWSTR};
        use windows::Win32::UI::Controls::Dialogs::{
            GetSaveFileNameW, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST,
            OPENFILENAMEW,
        };

        let filter: Vec<u16> = "MP4 Video (*.mp4)\0*.mp4\0\0".encode_utf16().collect();
        let title = HSTRING::from("Salvar gravação de tela");
        let def_ext = HSTRING::from("mp4");
        let default_name = default_dest
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("gravacao.mp4");
        let init_dir = default_dest.parent().map(|p| {
            let _ = std::fs::create_dir_all(p);
            HSTRING::from(p.to_string_lossy().as_ref())
        });

        let mut file_buf = vec![0u16; 1024];
        for (i, ch) in default_name.encode_utf16().enumerate() {
            file_buf[i] = ch;
        }

        let mut ofn = OPENFILENAMEW {
            lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
            lpstrFilter: PCWSTR(filter.as_ptr()),
            nFilterIndex: 1,
            lpstrFile: PWSTR(file_buf.as_mut_ptr()),
            nMaxFile: file_buf.len() as u32,
            lpstrInitialDir: init_dir
                .as_ref()
                .map(|s| PCWSTR(s.as_ptr()))
                .unwrap_or_else(PCWSTR::null),
            lpstrTitle: PCWSTR(title.as_ptr()),
            Flags: OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
            lpstrDefExt: PCWSTR(def_ext.as_ptr()),
            ..Default::default()
        };

        if !unsafe { GetSaveFileNameW(&mut ofn) }.as_bool() {
            return Ok(None);
        }

        let nul_pos = file_buf
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(file_buf.len());
        let mut dest = PathBuf::from(String::from_utf16_lossy(&file_buf[..nul_pos]));
        if dest.extension().is_none() {
            dest.set_extension("mp4");
        }
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create save directory: {e}"))?;
        }
        std::fs::copy(&src_path, &dest).map_err(|e| format!("failed to copy recording: {e}"))?;
        Ok(Some(dest))
    })
    .await
    .map_err(|e| format!("Windows save recording task panicked: {e}"))?
}

/// Fallback neutro de gravação fora do Linux e Windows.
/// Input: `_src_path`, `_default_dest` | Output: `Err` indicando ausência de suporte.
#[cfg(all(not(target_os = "linux"), not(target_os = "windows")))]
async fn save_recording_via_portal(
    _src_path: PathBuf,
    _default_dest: PathBuf,
) -> Result<Option<PathBuf>, String> {
    Err("Save recording dialog unsupported on this platform".to_string())
}

/// Executa a captura inicial da tela ou janela usando o backend apropriado (`Wayland` portal, `X11` ou `Windows.Graphics.Capture`) em tarefa assíncrona.
/// Input: `mode` (`CaptureMode`), `is_wayland` (`bool`) | Output: `Task<AppMessage>` emitindo `CaptureReady`
#[cfg(target_os = "linux")]
fn start_capture_task(mode: CaptureMode, is_wayland: bool, attempt: AttemptId) -> Task<AppMessage> {
    Task::perform(
        async move {
            if is_wayland {
                let backend = PortalCaptureBackend::new();
                if mode == CaptureMode::Window {
                    backend
                        .capture_window()
                        .await
                        .map(|img| (img, backend.supports_window_mode(), Vec::new(), None))
                        .map_err(|e| e.to_string())
                } else {
                    // Sem limite, um portal mudo deixaria o processo preso ao bloqueio para sempre.
                    tokio::time::timeout(Duration::from_secs(90), capture_desktop_with_binding())
                        .await
                        .map_err(|_| "o portal de captura não respondeu".to_string())
                        .and_then(|res| res.map_err(|e| e.to_string()))
                        .map(|(img, binding)| {
                            (
                                img,
                                backend.supports_window_mode(),
                                Vec::new(),
                                Some(binding),
                            )
                        })
                        .map_err(|e| e.to_string())
                }
            } else {
                let backend = X11CaptureBackend::new();
                let img = backend.capture_desktop().await.map_err(|e| e.to_string())?;
                let windows = list_x11_windows().unwrap_or_default();
                Ok((img, backend.supports_window_mode(), windows, None))
            }
        },
        move |res| AppMessage::CaptureReady(attempt, res),
    )
}

/// Executa a captura inicial no Windows 11 via `WindowsCaptureBackend` e enumeração Win32/DWM de janelas.
/// Input: `_mode` (`CaptureMode`), `_is_wayland` (`bool`) | Output: `Task<AppMessage>` emitindo `CaptureReady`.
#[cfg(target_os = "windows")]
fn start_capture_task(
    _mode: CaptureMode,
    _is_wayland: bool,
    attempt: AttemptId,
) -> Task<AppMessage> {
    Task::perform(
        async move {
            let backend = WindowsCaptureBackend::new();
            let img = backend.capture_desktop().await.map_err(|e| e.to_string())?;
            let windows = list_windows().unwrap_or_default();
            Ok((img, backend.supports_window_mode(), windows, None))
        },
        move |res| AppMessage::CaptureReady(attempt, res),
    )
}

/// Fallback neutro de captura inicial fora do Linux e Windows.
/// Input: `_mode` (`CaptureMode`), `_is_wayland` (`bool`) | Output: `Task<AppMessage>` com erro.
#[cfg(all(not(target_os = "linux"), not(target_os = "windows")))]
fn start_capture_task(
    _mode: CaptureMode,
    _is_wayland: bool,
    attempt: AttemptId,
) -> Task<AppMessage> {
    Task::perform(
        async move { Err("Capture backend unsupported on this platform".to_string()) },
        move |res| AppMessage::CaptureReady(attempt, res),
    )
}

/// Assinatura compartilhada que escuta `Escape`, `Enter`, `Ctrl+O`, `Ctrl+V`, arquivos soltos e eventos de fechamento de janelas.
/// Input: nenhum | Output: `Subscription<AppMessage>` combinada
fn common_subscription() -> Subscription<AppMessage> {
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
}

// --- Runner A: iced::daemon (GNOME Wayland + X11) ---

/// Adaptador do daemon padrão `iced::daemon` usado em sessões X11 e GNOME Wayland.
/// Armazena: `core` (`AppCore`) | Principais métodos: `title`, `update`, `view`, `theme`, `subscription`
struct IcedApp {
    core: AppCore,
}

impl IcedApp {
    /// Retorna o título contextual exibido nas decorações padrão do sistema conforme o tipo da janela `id`.
    /// Input: `&self`, `id` (`iced::window::Id`) | Output: `String` com o título da janela
    fn title(&self, id: iced::window::Id) -> String {
        match self.core.windows.get(&id) {
            Some(WindowInfo::History) => "Histórico — LX Snipping Tool".to_string(),
            Some(WindowInfo::Home) => "Captura de tela — LX Snipping Tool".to_string(),
            Some(WindowInfo::RecordingBar) => "Gravando tela".to_string(),
            Some(WindowInfo::RecordingToast) => "Iniciando gravação".to_string(),
            _ => "LX Snipping Tool".to_string(),
        }
    }

    /// Encaminha mensagens recebidas ao controlador central `AppCore::update_core` sem `layershell`.
    /// Input: `&mut self`, `msg` (`AppMessage`) | Output: `Task<AppMessage>`
    fn update(&mut self, msg: AppMessage) -> Task<AppMessage> {
        self.core.update_core(msg, false)
    }

    /// Delega a renderização da janela `id` para `AppCore::view_core`.
    /// Input: `&self`, `id` (`iced::window::Id`) | Output: `Element<'_, AppMessage>`
    fn view(&self, id: iced::window::Id) -> Element<'_, AppMessage> {
        self.core.view_core(id)
    }

    /// Retorna o tema claro ou escuro do Iced sincronizado com o sistema e alternância do editor.
    /// Input: `&self`, `_id` (`iced::window::Id`) | Output: `iced::Theme`
    fn theme(&self, _id: iced::window::Id) -> iced::Theme {
        system_iced_theme(self.core.current_dark_theme())
    }

    /// Conecta o runner à assinatura comum de teclado e eventos de janela.
    /// Input: `&self` | Output: `Subscription<AppMessage>`
    fn subscription(&self) -> Subscription<AppMessage> {
        common_subscription()
    }
}

// --- Runner B: iced_layershell::build_pattern::daemon (KDE/wlroots Wayland no Linux) ---

/// Mensagem wrapper gerada pela macro `to_layer_message` para o runner `iced_layershell`.
/// Armazena: variante `Core(AppMessage)` e variantes de controle layer-shell | Principais métodos: nenhum (enumeração de mensagens)
#[cfg(target_os = "linux")]
#[to_layer_message(multi, info_name = "WindowInfo")]
#[derive(Debug, Clone)]
enum LayerMsg {
    Core(AppMessage),
}

/// Adaptador de daemon `iced_layershell` para compositores Wayland baseados em wlroots/KDE.
/// Armazena: `core` (`AppCore`) | Principais métodos: `namespace`, `update`, `view`, `theme`, `subscription`, `id_info`, `set_id_info`, `remove_id`
#[cfg(target_os = "linux")]
struct LayerShellApp {
    core: AppCore,
}

#[cfg(target_os = "linux")]
impl LayerShellApp {
    /// Informa ao compositor Wayland o identificador namespace `wlr-layer-shell` da aplicação.
    /// Input: `&self` | Output: `String` com o App ID reverso
    fn namespace(&self) -> String {
        "io.github.lx_snippingtool.SnippingTool".to_string()
    }

    /// Processa mensagens `LayerMsg::Core` e solicita abertura de superfície layer-shell quando o overlay se torna ativo.
    /// Input: `&mut self`, `msg` (`LayerMsg`) | Output: `Task<LayerMsg>`
    fn update(&mut self, msg: LayerMsg) -> Task<LayerMsg> {
        match msg {
            LayerMsg::Core(core_msg) => {
                let was_overlay = matches!(self.core.phase, AppPhase::Overlay(_));
                let task = self.core.update_core(core_msg, true).map(LayerMsg::Core);
                let is_overlay = matches!(self.core.phase, AppPhase::Overlay(_));

                if !was_overlay && is_overlay {
                    let open_layer = Task::done(LayerMsg::NewLayerShell {
                        settings: iced_layershell::reexport::NewLayerShellSettings {
                            layer: Layer::Overlay,
                            keyboard_interactivity: KeyboardInteractivity::Exclusive,
                            anchor: Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right,
                            ..Default::default()
                        },
                        info: WindowInfo::Overlay(None),
                    });
                    return Task::batch([task, open_layer]);
                }
                task
            }
            _ => Task::none(),
        }
    }

    /// Renderiza a janela `id` via `AppCore::view_core` mapeando mensagens para `LayerMsg::Core`.
    /// Input: `&self`, `id` (`iced::window::Id`) | Output: `Element<'_, LayerMsg>`
    fn view(&self, id: iced::window::Id) -> Element<'_, LayerMsg> {
        self.core.view_core(id).map(LayerMsg::Core)
    }

    /// Retorna o tema claro ou escuro do Iced sincronizado com o ambiente e alternância do editor para o runner layer-shell.
    /// Input: `&self` | Output: `iced::Theme`
    fn theme(&self) -> iced::Theme {
        system_iced_theme(self.core.current_dark_theme())
    }

    /// Expõe a assinatura comum de eventos mapeada para `LayerMsg::Core`.
    /// Input: `&self` | Output: `Subscription<LayerMsg>`
    fn subscription(&self) -> Subscription<LayerMsg> {
        common_subscription().map(LayerMsg::Core)
    }

    /// Consulta os metadados `WindowInfo` associados a um ID de superfície/janela.
    /// Input: `&self`, `id` (`iced::window::Id`) | Output: `Option<WindowInfo>`
    fn id_info(&self, id: iced::window::Id) -> Option<WindowInfo> {
        self.core.windows.get(&id).cloned()
    }

    /// Registra ou atualiza o `WindowInfo` associado a uma janela gerenciada pelo `iced_layershell`.
    /// Input: `&mut self`, `id` (`iced::window::Id`), `info` (`WindowInfo`) | Output: `()`
    fn set_id_info(&mut self, id: iced::window::Id, info: WindowInfo) {
        self.core.windows.insert(id, info);
    }

    /// Remove o registro de `WindowInfo` ao destruir a janela informada.
    /// Input: `&mut self`, `id` (`iced::window::Id`) | Output: `()`
    fn remove_id(&mut self, id: iced::window::Id) {
        self.core.windows.remove(&id);
    }
}

/// Tenta adquirir a trava exclusiva de captura em `$XDG_RUNTIME_DIR/lx-snippingtool.lock`.
/// Input: nenhum | Output: `Some(File)` enquanto a trava for nossa, `None` se ocupada ou inacessível.
fn try_capture_lock() -> Option<File> {
    let runtime_dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let lock_path = runtime_dir.join("lx-snippingtool.lock");
    let file = match OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_path)
    {
        Ok(f) => f,
        Err(err) => {
            warn!(error = %err, path = %lock_path.display(), "failed to open lockfile");
            return None;
        }
    };
    file.try_lock().ok().map(|()| file)
}

/// Adquire a trava na inicialização e encerra o processo se outra captura estiver ativa.
/// Input: nenhum | Output: `Some(File)` mantendo a trava.
fn acquire_single_instance_lock() -> Option<File> {
    let lock = try_capture_lock();
    if lock.is_none() {
        info!("another lx-snippingtool capture overlay is active; exiting");
        std::process::exit(0);
    }
    lock
}

/// Determina se deve usar o runner `iced_layershell` (Wayland fora do GNOME).
/// Input: `is_wayland` (`bool`) | Output: `bool` (`true` quando em Wayland não-GNOME)
#[cfg(target_os = "linux")]
fn should_use_layershell(is_wayland: bool) -> bool {
    if !is_wayland {
        return false;
    }
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    !desktop.to_ascii_uppercase().contains("GNOME")
}

/// Ícone próprio do aplicativo, instalado por `--install-desktop`.
#[cfg(target_os = "linux")]
const ICON_SVG: &[u8] =
    include_bytes!("../../../packaging/io.github.lx_snippingtool.SnippingTool.svg");

/// Instala ou remove o lançador `.desktop` e o ícone do usuário.
/// Input: `uninstall` | Output: linhas a imprimir no terminal, ou a mensagem de erro.
#[cfg(target_os = "linux")]
fn run_desktop_command(uninstall: bool) -> Result<Vec<String>, String> {
    let data_home = lx_snip_core::desktop::user_data_home(|name| std::env::var(name).ok())
        .ok_or_else(|| "neither XDG_DATA_HOME nor HOME is set".to_string())?;
    let mut lines = Vec::new();

    if uninstall {
        let report = lx_snip_core::desktop::uninstall_desktop_files(&data_home, ICON_SVG)
            .map_err(|err| err.to_string())?;
        lines.extend(
            report
                .removed
                .iter()
                .map(|path| format!("Removed {}", path.display())),
        );
        lines.extend(
            report
                .kept
                .iter()
                .map(|path| format!("Kept {} (not created by lx-snippingtool)", path.display())),
        );
        if lines.is_empty() {
            lines.push("Nothing to remove.".to_string());
        }
    } else {
        let exe = std::env::current_exe().map_err(|err| err.to_string())?;
        let report = lx_snip_core::desktop::install_desktop_files(&data_home, &exe, ICON_SVG)
            .map_err(|err| err.to_string())?;
        lines.push(format!("Installed {}", report.paths.desktop_file.display()));
        if report.icon_written {
            lines.push(format!("Installed {}", report.paths.icon_file.display()));
        } else {
            lines.push(format!(
                "Kept existing icon {}",
                report.paths.icon_file.display()
            ));
        }
        lines.push("Undo with: lx-snippingtool --uninstall-desktop".to_string());
    }

    let _ = Command::new("update-desktop-database")
        .arg(data_home.join("applications"))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    Ok(lines)
}

/// Registra o executável no menu Run do usuário (`HKCU\...\Run` com `--tray`) e grava o AUMID para Toast/Ctrl+Shift+S no Windows 11.
/// Input: nenhum | Output: `Result<(), String>`.
#[cfg(target_os = "windows")]
fn install_windows_shortcut() -> Result<(), String> {
    use std::ffi::c_void;
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};

    notification::ensure_aumid_registered();
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let cmd = format!("\"{}\" --tray", exe.display());
    let cmd_wide: Vec<u16> = format!("{cmd}\0").encode_utf16().collect();

    let subkey = HSTRING::from(r"Software\Microsoft\Windows\CurrentVersion\Run");
    let value_name = HSTRING::from("LxSnippingTool");
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &subkey,
            &value_name,
            REG_SZ.0,
            Some(cmd_wide.as_ptr() as *const c_void),
            (cmd_wide.len() * std::mem::size_of::<u16>()) as u32,
        )
        .map_err(|e| format!("RegSetKeyValueW failed: {e}"))?;
    }
    println!("Registered startup tray + Ctrl+Shift+S hotkey -> {cmd}");
    Ok(())
}

/// Inicia outro processo deste mesmo executável (captura, Ajustes ou outro editor).
/// Input: `args` com os argumentos de `capture_command_args`, `settings_command_args` ou `editor_command_args` | Output: `Ok(())` quando o processo
/// filho foi criado, ou a mensagem do erro.
///
/// O `Child` é descartado de propósito: o filho continua depois de este processo sair, e a
/// entrada padrão é nula para não segurar o terminal do chamador.
fn spawn_capture<S: AsRef<std::ffi::OsStr>>(args: &[S]) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    Command::new(exe)
        .args(args)
        .stdin(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Data e hora usadas pela prévia do nome de arquivo na tela inicial.
/// Input: nenhum | Output: `Stamp` no fuso local no Linux e em UTC nas demais plataformas.
fn home_stamp() -> lx_snip_core::settings::Stamp {
    #[cfg(target_os = "linux")]
    {
        local_clock::now_stamp()
    }
    #[cfg(not(target_os = "linux"))]
    {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
            .unwrap_or(0);
        lx_snip_core::save_plan::stamp_from_unix(now, 0)
    }
}

/// Ponto de entrada principal que inicializa telemetria, interpreta CLI, executa o daemon gráfico e mantém clipboard pós-saída.
/// Input: nenhum | Output: `()` (ou término via `std::process::exit` em erro fatal)
fn main() {
    #[cfg(target_os = "windows")]
    {
        capture_windows::ensure_per_monitor_dpi_aware();
        notification::ensure_aumid_registered();
    }

    init_telemetry();
    let cli = Cli::parse();

    #[cfg(target_os = "linux")]
    if cli.hold_clipboard {
        if let Err(err) = holder::run(cli.hold_notify, cli.hold_offer_edit) {
            eprintln!("{err}");
            std::process::exit(1);
        }
        return;
    }

    #[cfg(target_os = "linux")]
    if cli.prototype_live {
        if let Err(err) = capture_live::run(&PathBuf::from("target/prototype-live")) {
            eprintln!("Protótipo ao vivo: {err}");
            std::process::exit(1);
        }
        return;
    }

    #[cfg(target_os = "linux")]
    if cli.install_shortcut || cli.uninstall_shortcut {
        let (message, code) = if cli.uninstall_shortcut {
            shortcut_setup::run_uninstall_shortcut()
        } else {
            shortcut_setup::run_install_shortcut()
        };
        if code == 0 {
            println!("{message}");
            return;
        }
        eprintln!("{message}");
        std::process::exit(code);
    }

    #[cfg(not(target_os = "linux"))]
    if cli.uninstall_shortcut {
        eprintln!("--uninstall-shortcut is not available on this OS yet");
        std::process::exit(1);
    }

    if cli.install_desktop || cli.uninstall_desktop {
        #[cfg(target_os = "linux")]
        let res = run_desktop_command(cli.uninstall_desktop);
        #[cfg(not(target_os = "linux"))]
        let res: Result<Vec<String>, String> =
            Err("--install-desktop is only available on Linux".to_string());
        match res {
            Ok(lines) => {
                for line in lines {
                    println!("{line}");
                }
                return;
            }
            Err(err) => {
                eprintln!("{err}");
                std::process::exit(1);
            }
        }
    }

    #[cfg(not(target_os = "linux"))]
    if cli.install_shortcut {
        #[cfg(target_os = "windows")]
        let res = install_windows_shortcut();
        #[cfg(not(target_os = "windows"))]
        let res: Result<(), String> = Err("Shortcut registration unsupported on this OS".into());

        if let Err(err) = res {
            eprintln!("Failed to register shortcut: {err}");
            std::process::exit(1);
        }
        return;
    }

    #[cfg(target_os = "windows")]
    if cli.tray && cli.mode.is_none() && cli.editor.is_none() && !cli.history && !cli.home {
        tray::run_resident_tray_and_hotkey();
        return;
    }

    if cli.tray {
        tray::spawn_tray_if_available();
    }

    recorder::cleanup_abandoned_recordings();

    let config = match load_or_default() {
        Ok(c) => c.sanitized(),
        Err(err) => {
            warn!(error = %err, "failed to load config; using defaults");
            AppConfig::default()
        }
    };

    let store = SnipStore::new_default(config.history_max_items).unwrap_or_else(|_| {
        SnipStore::new(
            std::env::temp_dir().join("lx-snips"),
            config.history_max_items,
        )
    });

    let launch_plan = match plan_launch(&cli.launch_args()) {
        Ok(plan) => plan,
        Err(err) => {
            eprintln!("{err}");
            std::process::exit(2);
        }
    };
    let (overrides, entry) = match &launch_plan.intent {
        LaunchIntent::Capture { overrides, entry } => (*overrides, *entry),
        _ => (
            LaunchOverrides {
                private: launch_plan.private_override,
                ..LaunchOverrides::default()
            },
            EntryDefaults::default(),
        ),
    };
    let launch = resolve_launch(&overrides, &entry, &config);
    let mode = launch.mode;
    let delay_secs = launch.delay_secs;
    let private = launch.private;

    let is_capture_invocation = matches!(launch_plan.intent, LaunchIntent::Capture { .. });
    let mut lock_guard = if is_capture_invocation {
        acquire_single_instance_lock()
    } else {
        None
    };

    #[cfg(target_os = "linux")]
    let is_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    #[cfg(not(target_os = "linux"))]
    let is_wayland = false;

    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let live = match resolve_live(launch.timing, is_wayland, &desktop, mode, delay_secs) {
        Ok(live) => live && is_capture_invocation,
        Err(err) if overrides.timing.is_some() && is_capture_invocation => {
            eprintln!("{err}");
            std::process::exit(2);
        }
        Err(err) => {
            warn!(error = %err, "ao vivo das preferências indisponível; usando congelado");
            false
        }
    };
    // A seleção ao vivo acontece antes da interface; o recorte segue o fluxo normal.
    let mut preselected: Option<CapturedImage> = None;
    let mut live_boot: Option<LiveBoot> = None;
    #[cfg(target_os = "linux")]
    if live {
        match capture_live::capture() {
            Ok(capture_live::LiveOutcome::Image(image)) => preselected = Some(image),
            Ok(capture_live::LiveOutcome::Cancelled) => return,
            Ok(capture_live::LiveOutcome::Handoff(handoff)) => {
                live_boot = Some(match handoff {
                    capture_live::Handoff::Delayed {
                        delay_secs,
                        selection,
                    } => LiveBoot {
                        delay_secs,
                        mode,
                        selection: Some(selection),
                        record: None,
                    },
                    capture_live::Handoff::Window { delay_secs } => LiveBoot {
                        delay_secs,
                        mode: CaptureMode::Window,
                        selection: None,
                        record: None,
                    },
                    capture_live::Handoff::Record {
                        target,
                        with_system_audio,
                        with_mic,
                        binding,
                    } => LiveBoot {
                        delay_secs: 0,
                        mode,
                        selection: None,
                        record: Some((target, with_system_audio, with_mic, binding)),
                    },
                });
            }
            Err(err) => {
                eprintln!("{err}");
                std::process::exit(1);
            }
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = live;

    let origin = launch.origin;
    let after = overrides.after;

    let system_dark = config
        .theme
        .resolve_dark(native_ui::detect_system_dark_theme());
    let initial_phase = match &launch_plan.intent {
        LaunchIntent::Editor(path) => {
            let loaded = if path.as_os_str() == "-" {
                editor_from_reader(std::io::stdin().lock())
            } else {
                editor_from_file(path)
            };
            match loaded {
                Ok(ed) => AppPhase::Editor(ed.with_theme(UiTheme::from_dark(system_dark))),
                Err(err) => AppPhase::Error(err),
            }
        }
        LaunchIntent::History => AppPhase::History(HistoryState::new(store.clone())),
        LaunchIntent::Home | LaunchIntent::Settings => {
            let mut screen = HomeScreen::new(&config, launch_plan.private_override, Vec::new());
            let entries = store.list().unwrap_or_default();
            screen.home.set_recents(recent_items_in(
                screen.language(),
                &entries,
                std::time::SystemTime::now(),
                MAX_RECENTS,
            ));
            if launch_plan.intent == LaunchIntent::Settings {
                screen = screen.with_settings_open(&home_stamp());
            }
            AppPhase::Home(Box::new(screen))
        }
        LaunchIntent::Capture { .. } => AppPhase::Capturing,
    };

    #[cfg(not(target_os = "linux"))]
    let pending_clipboard: Arc<Mutex<Option<ClipboardJob>>> = Arc::new(Mutex::new(None));
    #[cfg(not(target_os = "linux"))]
    let notify = config.notify;

    #[cfg(target_os = "linux")]
    let ran_layershell = {
        let use_layershell = preselected.is_none()
            && live_boot.is_none()
            && is_capture_invocation
            && should_use_layershell(is_wayland);
        if use_layershell {
            let mut core = AppCore::new(
                initial_phase.clone(),
                mode,
                delay_secs,
                config.clone(),
                store.clone(),
                #[cfg(not(target_os = "linux"))]
                pending_clipboard.clone(),
                is_wayland,
                system_dark,
                lock_guard.take(),
            );
            core.origin = origin;
            core.after = after;
            core.private = private;
            core.uses_layershell = true;
            let res = iced_layershell::build_pattern::daemon(
                LayerShellApp::namespace,
                LayerShellApp::update,
                LayerShellApp::view,
                LayerShellApp::id_info,
                LayerShellApp::set_id_info,
                LayerShellApp::remove_id,
            )
            .theme(LayerShellApp::theme)
            .subscription(LayerShellApp::subscription)
            .layer_settings(LayerShellSettings {
                anchor: Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right,
                ..Default::default()
            })
            .run_with(move || {
                let mut app = LayerShellApp { core };
                let task = app.core.initial_iced_task().map(LayerMsg::Core);
                (app, task)
            });

            if let Err(err) = res {
                error!(error = %err, "iced_layershell daemon exited with error");
            }
            true
        } else {
            false
        }
    };
    #[cfg(not(target_os = "linux"))]
    let ran_layershell = false;

    if !ran_layershell {
        let mut core = AppCore::new(
            initial_phase,
            mode,
            delay_secs,
            config,
            store,
            #[cfg(not(target_os = "linux"))]
            pending_clipboard.clone(),
            is_wayland,
            system_dark,
            lock_guard.take(),
        );
        core.preselected = preselected.take();
        core.live_boot = live_boot.take();
        core.origin = origin;
        core.after = after;
        core.private = private;
        let res = iced::daemon(IcedApp::title, IcedApp::update, IcedApp::view)
            .theme(IcedApp::theme)
            .subscription(IcedApp::subscription)
            .run_with(move || {
                let mut app = IcedApp { core };
                let task = app.core.initial_iced_task();
                (app, task)
            });

        if let Err(err) = res {
            error!(error = %err, "iced daemon exited with error");
        }
    }

    // Release the single-instance capture lock before exiting.
    drop(lock_guard.take());

    // No Linux cada cópia já tem seu processo responsável; nada é republicado aqui.
    #[cfg(not(target_os = "linux"))]
    if let Some(job) = pending_clipboard.lock().ok().and_then(|mut g| g.take()) {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build();
        if let Ok(rt) = rt {
            rt.block_on(async move {
                // Edição a partir da memória só existe no Linux.
                let _ = job.offer_memory_edit;
                if let Err(err) = AutoClipboardBackend::new()
                    .copy_png_and_hold(job.png_bytes)
                    .await
                {
                    warn!(error = %err, "clipboard copy failed");
                }
                if notify && !job.snip_path.as_os_str().is_empty() {
                    notification::notify_and_listen_for_edit(job.snip_path).await;
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::CliMode;

    /// Monta um `AppCore` com trava própria, sem abrir janelas.
    /// Input: modo de captura | Output: núcleo em `Capturing`.
    fn frozen_core(mode: CaptureMode) -> AppCore {
        let dir = std::env::temp_dir().join("lx-snippingtool-frozen-test");
        let lock = File::create(dir.with_extension("lock")).unwrap();
        AppCore::new(
            AppPhase::Capturing,
            mode,
            0,
            AppConfig::default(),
            SnipStore::new(dir, 1),
            #[cfg(not(target_os = "linux"))]
            Arc::new(Mutex::new(None)),
            false,
            false,
            Some(lock),
        )
    }

    /// Simula a resposta da fonte com um quadro 2x2.
    /// Input: tentativa | Output: `AppMessage::CaptureReady`.
    fn frame_message(attempt: AttemptId) -> AppMessage {
        let image = CapturedImage {
            rgba: vec![0u8; 16],
            width: 2,
            height: 2,
            outputs: vec![],
        };
        AppMessage::CaptureReady(attempt, Ok((image, false, Vec::new(), None)))
    }

    #[test]
    fn frozen_capture_shows_the_overlay_only_for_the_current_attempt() {
        let mut core = frozen_core(CaptureMode::Rect);
        core.uses_layershell = true;
        let _ = core.begin_capture(0);
        let attempt = core.coordinator.attempt().unwrap();

        let _ = core.update_core(frame_message(AttemptId(attempt.0 + 1)), true);
        assert!(matches!(core.phase, AppPhase::Capturing));
        assert!(core.frame.is_none());

        let _ = core.update_core(frame_message(attempt), true);
        assert!(matches!(core.phase, AppPhase::Overlay(_)));
        assert!(core.capture_lock.is_some());
    }

    #[test]
    fn cancelling_releases_the_lock_and_ignores_the_late_frame() {
        let mut core = frozen_core(CaptureMode::Rect);
        let _ = core.begin_capture(0);
        let attempt = core.coordinator.attempt().unwrap();
        let _ = core.update_core(AppMessage::Cancel, true);
        assert!(core.capture_lock.is_none());

        let _ = core.update_core(frame_message(attempt), true);
        assert!(!matches!(core.phase, AppPhase::Overlay(_)));
    }

    #[test]
    fn editor_opens_from_png_bytes_without_a_file() {
        let png = encode_rgba(&[255; 24], 3, 2, ExportFormat::Png);
        assert!(png.is_ok());
        if let Ok(png) = png {
            let editor = editor_from_reader(png.as_slice());
            assert!(matches!(editor, Ok(e) if e.width == 3 && e.height == 2));
        }
        assert!(editor_from_reader(&b"not a png"[..]).is_err());
    }

    #[test]
    fn delivery_follows_entry_point_and_explicit_choice() {
        let config = AppConfig {
            auto_copy: false,
            ..AppConfig::default()
        };
        let window = delivery_plan(EntryPoint::Window, None, &config, false);
        assert!(window.edit && !window.copy);
        let quick = delivery_plan(EntryPoint::Quick, None, &config, false);
        assert!(quick.copy && !quick.edit);
        let both = delivery_plan(
            EntryPoint::Quick,
            Some(AfterCapture::CopyEdit),
            &config,
            false,
        );
        assert!(both.copy && both.edit);

        let prefers_copy = AppConfig {
            after_capture: Some(AfterCapture::Copy),
            ..config
        };
        let window = delivery_plan(EntryPoint::Window, None, &prefers_copy, false);
        assert!(window.copy && !window.edit);
        let chosen = delivery_plan(
            EntryPoint::Window,
            Some(AfterCapture::Edit),
            &prefers_copy,
            false,
        );
        assert!(chosen.edit && !chosen.copy);

        let cfg = AppConfig {
            save_original_to_history: true,
            ..AppConfig::default()
        };
        assert!(!delivery_plan(EntryPoint::Window, None, &cfg, true).history);
        assert!(delivery_plan(EntryPoint::Window, None, &cfg, false).history);
    }

    #[test]
    fn live_timing_is_explicit_and_never_silently_replaced() {
        let ok = |timing| resolve_live(timing, true, "ubuntu:GNOME", CaptureMode::Rect, 0);
        assert_eq!(ok(TimingPreference::Live), Ok(true));
        assert_eq!(ok(TimingPreference::Auto), Ok(false));
        assert_eq!(ok(TimingPreference::Frozen), Ok(false));
        assert!(
            resolve_live(TimingPreference::Live, false, "GNOME", CaptureMode::Rect, 0).is_err()
        );
        assert!(resolve_live(TimingPreference::Live, true, "KDE", CaptureMode::Rect, 0).is_err());
        assert!(resolve_live(TimingPreference::Live, true, "GNOME", CaptureMode::Rect, 3).is_err());
        assert!(resolve_live(
            TimingPreference::Live,
            true,
            "GNOME",
            CaptureMode::Window,
            0
        )
        .is_err());
    }

    #[test]
    fn cli_parses_modes_and_flags() {
        let cli = Cli::try_parse_from([
            "lx-snippingtool",
            "--mode",
            "freeform",
            "--delay",
            "5",
            "--tray",
        ])
        .unwrap();
        assert!(matches!(cli.mode, Some(CliMode::Freeform)));
        assert_eq!(cli.delay, Some(5));
        assert!(cli.tray);
        assert!(!cli.history);
        assert!(cli.editor.is_none());
    }
}

#[cfg(test)]
#[path = "tests/editor_settings_acceptance.rs"]
mod editor_settings_acceptance;

#[cfg(test)]
#[path = "tests/open_with_acceptance.rs"]
mod open_with_acceptance;

#[cfg(test)]
#[path = "tests/desktop_install_acceptance.rs"]
mod desktop_install_acceptance;

#[cfg(test)]
#[path = "tests/drop_open_acceptance.rs"]
mod drop_open_acceptance;
