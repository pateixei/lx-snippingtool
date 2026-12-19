//! Módulo: `notification`
//! Objetivos: Enviar notificações desktop pós-cópia (`ashpd` no Linux; WinRT Toast Notification com `AppUserModelID` no Windows 11) e abrir o editor ao clicar em "Edit".
//! Principais itens: `notify_and_listen_for_edit`, `notify_and_listen_for_edit_in_memory`, `withdraw` e `spawn_editor` (além de `APP_AUMID` e `ensure_aumid_registered` no Windows).
//! Última alteração: 2026-12-19

use std::path::{Path, PathBuf};
use std::process::Command;

use tracing::{info, warn};

/// Identificador explícito `AppUserModelID` usado no registro de notificações Toast e janela no Windows 11.
#[cfg(target_os = "windows")]
pub const APP_AUMID: &str = "io.github.lx_snippingtool.SnippingTool";

/// Registra o `AppUserModelID` no registro do usuário e associa-o ao processo atual no Windows 11.
/// Input: nenhum | Output: nenhum (`()`).
#[cfg(target_os = "windows")]
pub fn ensure_aumid_registered() {
    use std::ffi::c_void;
    use std::sync::Once;
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;

    static AUMID_ONCE: Once = Once::new();
    AUMID_ONCE.call_once(|| {
        let subkey = HSTRING::from(format!("Software\\Classes\\AppUserModelId\\{APP_AUMID}"));
        let value_name = HSTRING::from("DisplayName");
        let display_wide: Vec<u16> = "LX Snipping Tool\0".encode_utf16().collect();
        let cb_bytes = (display_wide.len() * std::mem::size_of::<u16>()) as u32;
        unsafe {
            let _ = RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &subkey,
                &value_name,
                REG_SZ.0,
                Some(display_wide.as_ptr() as *const c_void),
                cb_bytes,
            );
            let _ = SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(APP_AUMID));
        }
    });
}

/// Notifica a cópia de uma captura já salva e abre o editor se a ação "Edit" for escolhida.
/// Input: `snip_path` do PNG no histórico | Output: futuro que aguarda a ação.
#[cfg(target_os = "linux")]
pub async fn notify_and_listen_for_edit(snip_path: PathBuf) {
    let id = new_notification_id();
    notify_and_wait(&id, || {
        info!(path = %snip_path.display(), "notification clicked; launching editor");
        spawn_editor(&snip_path);
    })
    .await;
}

/// Notifica a cópia de uma captura mantida só em memória; "Edit" envia o PNG ao editor por stdin.
/// Input: `id` da notificação e `png` | Output: futuro que aguarda a ação, sem criar arquivo.
#[cfg(target_os = "linux")]
pub async fn notify_and_listen_for_edit_in_memory(id: String, png: Vec<u8>) {
    notify_and_wait(&id, || {
        info!("notification clicked; launching editor from memory");
        spawn_editor_from_memory(png);
    })
    .await;
}

/// Gera um identificador único de notificação.
/// Input: nenhum | Output: texto do identificador.
#[cfg(target_os = "linux")]
pub fn new_notification_id() -> String {
    format!("lx-snip-{}", uuid::Uuid::new_v4())
}

/// Retira a notificação quando o conteúdo que ela oferecia deixa de existir.
/// Input: `id` da notificação | Output: nenhum (falhas são apenas registradas).
#[cfg(target_os = "linux")]
pub async fn withdraw(id: &str) {
    use ashpd::desktop::notification::NotificationProxy;

    match NotificationProxy::new().await {
        Ok(proxy) => {
            if let Err(err) = proxy.remove_notification(id).await {
                warn!(error = %err, "failed to remove expired notification");
            }
        }
        Err(err) => warn!(error = %err, "failed to create ashpd NotificationProxy"),
    }
}

/// Publica a notificação pelo portal e executa `on_edit` se a ação for acionada.
/// Input: `id` e `on_edit` | Output: futuro que termina após a ação ou em falha do portal.
#[cfg(target_os = "linux")]
async fn notify_and_wait(id: &str, on_edit: impl FnOnce()) {
    use ashpd::desktop::notification::{Button, Notification, NotificationProxy};
    use tracing::debug;

    let proxy = match NotificationProxy::new().await {
        Ok(p) => p,
        Err(err) => {
            warn!(error = %err, "failed to create ashpd NotificationProxy");
            return;
        }
    };

    let notification = Notification::new("Snip copied to clipboard")
        .body("Click to open in the annotation editor.")
        .default_action("edit")
        .button(Button::new("Edit", "edit"));

    if let Err(err) = proxy.add_notification(id, notification).await {
        warn!(error = %err, "failed to send desktop notification");
        return;
    }

    let mut stream = match proxy.receive_action_invoked().await {
        Ok(s) => s,
        Err(err) => {
            debug!(error = %err, "failed to subscribe to notification action_invoked");
            return;
        }
    };

    use iced::futures::StreamExt;
    while let Some(action) = stream.next().await {
        if action.id() == id && action.name() == "edit" {
            on_edit();
            let _ = proxy.remove_notification(id).await;
            break;
        }
    }
}

/// Envia uma Toast Notification nativa do Windows 11 e escuta o clique na ação "Edit" por até 30 segundos.
/// Input: `snip_path` do PNG salvo localmente | Output: futuro assíncrono aguardando ativação, descarte ou timeout.
#[cfg(target_os = "windows")]
pub async fn notify_and_listen_for_edit(snip_path: PathBuf) {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;
    use tokio::sync::oneshot;
    use windows::core::{IInspectable, HSTRING};
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::Foundation::TypedEventHandler;
    use windows::UI::Notifications::{
        ToastDismissedEventArgs, ToastFailedEventArgs, ToastNotification, ToastNotificationManager,
    };

    use crate::capture_windows::WinRtScope;

    ensure_aumid_registered();
    let (tx, rx) = oneshot::channel::<bool>();
    let tx_slot = Arc::new(Mutex::new(Some(tx)));

    let send_res = tokio::task::spawn_blocking(move || -> Result<ToastNotification, String> {
        let _winrt = WinRtScope::enter_mta().map_err(|e| e.to_string())?;

        let xml_str = r#"<toast launch="action=edit"><visual><binding template="ToastGeneric"><text>Snip copied to clipboard</text><text>Click to open in the annotation editor.</text></binding></visual><actions><action content="Edit" arguments="action=edit" activationType="foreground"/></actions></toast>"#;
        let doc = XmlDocument::new().map_err(|e| format!("XmlDocument::new failed: {e}"))?;
        doc.LoadXml(&HSTRING::from(xml_str))
            .map_err(|e| format!("XmlDocument::LoadXml failed: {e}"))?;

        let toast = ToastNotification::CreateToastNotification(&doc)
            .map_err(|e| format!("CreateToastNotification failed: {e}"))?;

        let tx_act = Arc::clone(&tx_slot);
        let path_act = snip_path.clone();
        toast
            .Activated(&TypedEventHandler::<ToastNotification, IInspectable>::new(
                move |_, _| {
                    info!(path = %path_act.display(), "Windows toast notification activated; launching editor");
                    spawn_editor(&path_act);
                    if let Ok(mut guard) = tx_act.lock() {
                        if let Some(sender) = guard.take() {
                            let _ = sender.send(true);
                        }
                    }
                    Ok(())
                },
            ))
            .map_err(|e| format!("ToastNotification::Activated failed: {e}"))?;

        let tx_dis = Arc::clone(&tx_slot);
        toast
            .Dismissed(&TypedEventHandler::<ToastNotification, ToastDismissedEventArgs>::new(
                move |_, _| {
                    if let Ok(mut guard) = tx_dis.lock() {
                        if let Some(sender) = guard.take() {
                            let _ = sender.send(false);
                        }
                    }
                    Ok(())
                },
            ))
            .map_err(|e| format!("ToastNotification::Dismissed failed: {e}"))?;

        let tx_fail = Arc::clone(&tx_slot);
        toast
            .Failed(&TypedEventHandler::<ToastNotification, ToastFailedEventArgs>::new(
                move |_, _| {
                    if let Ok(mut guard) = tx_fail.lock() {
                        if let Some(sender) = guard.take() {
                            let _ = sender.send(false);
                        }
                    }
                    Ok(())
                },
            ))
            .map_err(|e| format!("ToastNotification::Failed failed: {e}"))?;

        let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_AUMID))
            .map_err(|e| format!("CreateToastNotifierWithId failed: {e}"))?;
        notifier
            .Show(&toast)
            .map_err(|e| format!("ToastNotifier::Show failed: {e}"))?;
        Ok(toast)
    })
    .await;

    match send_res {
        Ok(Ok(_keep_toast)) => {
            let _ = tokio::time::timeout(Duration::from_secs(30), rx).await;
        }
        Ok(Err(err)) => {
            warn!(error = %err, "failed to show Windows toast notification");
        }
        Err(err) => {
            warn!(error = %err, "Windows toast task panicked");
        }
    }
}

/// Inicia uma nova instância do executável com `--editor <snip_path>` de forma destacada.
/// Input: `snip_path` do arquivo PNG | Output: nenhum (gera processo filho desacoplado).
fn spawn_editor(snip_path: &Path) {
    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(err) => {
            warn!(error = %err, "failed to resolve current_exe for editor launch");
            return;
        }
    };

    if let Err(err) = Command::new(exe).arg("--editor").arg(snip_path).spawn() {
        warn!(error = %err, path = %snip_path.display(), "failed to spawn --editor process");
    }
}

/// Inicia o editor com `--editor -` e entrega o PNG pela entrada padrão.
/// Input: `png` em memória | Output: nenhum (gera processo filho desacoplado).
#[cfg(target_os = "linux")]
fn spawn_editor_from_memory(png: Vec<u8>) {
    use std::io::Write;
    use std::process::Stdio;

    let child = std::env::current_exe().and_then(|exe| {
        Command::new(exe)
            .args(["--editor", "-"])
            .stdin(Stdio::piped())
            .spawn()
    });
    match child {
        Ok(mut child) => {
            if let Some(mut stdin) = child.stdin.take() {
                // Em thread própria: o PNG excede o buffer do pipe e a escrita bloqueia.
                std::thread::spawn(move || {
                    if let Err(err) = stdin.write_all(&png) {
                        warn!(error = %err, "failed to send image to editor");
                    }
                });
            }
        }
        Err(err) => warn!(error = %err, "failed to spawn --editor process"),
    }
}
