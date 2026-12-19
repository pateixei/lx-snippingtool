//! Módulo: `notification`
//! Objetivos: Enviar notificações desktop pós-cópia (`org.freedesktop.Notifications` no Linux; WinRT Toast Notification com `AppUserModelID` no Windows 11) e abrir o editor ao clicar em "Edit".
//! Principais itens: `notify_and_listen_for_edit`, `notify_and_listen_for_edit_in_memory`, `withdraw` e `spawn_editor` (além de `APP_AUMID` e `ensure_aumid_registered` no Windows).
//! Última alteração: 2026-12-19

use std::path::{Path, PathBuf};
use std::process::Command;
#[cfg(target_os = "linux")]
use std::sync::atomic::{AtomicU32, Ordering};
#[cfg(target_os = "linux")]
use std::sync::Arc;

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
    notify_and_wait(&AtomicU32::new(0), || {
        info!(path = %snip_path.display(), "notification clicked; launching editor");
        spawn_editor(&snip_path);
    })
    .await;
}

/// Notifica a cópia de uma captura mantida só em memória; "Edit" envia o PNG ao editor por stdin.
/// Input: `sent` (recebe o identificador dado pelo servidor) e `png` | Output: futuro que aguarda a ação.
#[cfg(target_os = "linux")]
pub async fn notify_and_listen_for_edit_in_memory(sent: Arc<AtomicU32>, png: Vec<u8>) {
    notify_and_wait(&sent, || {
        info!("notification clicked; launching editor from memory");
        spawn_editor_from_memory(png);
    })
    .await;
}

/// Retira a notificação quando o conteúdo que ela oferecia deixa de existir.
/// Input: `id` dado pelo servidor (`0` se nada foi enviado) | Output: nenhum (falhas só são registradas).
#[cfg(target_os = "linux")]
pub async fn withdraw(id: u32) {
    if id == 0 {
        return;
    }
    let closed = match notification_proxy().await {
        Ok(proxy) => proxy.call::<_, _, ()>("CloseNotification", &(id,)).await,
        Err(err) => Err(err),
    };
    if let Err(err) = closed {
        warn!(error = %err, "failed to remove expired notification");
    }
}

/// Abre o serviço de notificações do desktop. O portal não serve aqui: o GNOME descarta, sem erro,
/// notificações de aplicativos sem arquivo `.desktop` instalado.
/// Input: nenhum | Output: proxy D-Bus de `org.freedesktop.Notifications`.
#[cfg(target_os = "linux")]
async fn notification_proxy() -> zbus::Result<zbus::Proxy<'static>> {
    let connection = zbus::Connection::session().await?;
    zbus::Proxy::new(
        &connection,
        "org.freedesktop.Notifications",
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
    )
    .await
}

/// Publica a notificação "copiado" com a ação de editar.
/// Input: `proxy` do serviço | Output: identificador atribuído pelo servidor.
#[cfg(target_os = "linux")]
async fn send_copied(proxy: &zbus::Proxy<'_>) -> zbus::Result<u32> {
    let actions = ["default", "Edit", "edit", "Edit"];
    let hints = std::collections::HashMap::<&str, zbus::zvariant::Value<'_>>::new();
    proxy
        .call(
            "Notify",
            &(
                "Snipping Tool",
                0u32,
                "accessories-screenshot",
                "Snip copied to clipboard",
                "Click to open in the annotation editor.",
                &actions[..],
                hints,
                -1i32,
            ),
        )
        .await
}

/// Publica a notificação e executa `on_edit` se uma das ações for acionada.
/// Input: `sent` e `on_edit` | Output: futuro que termina na ação, no fechamento ou em falha.
#[cfg(target_os = "linux")]
async fn notify_and_wait(sent: &AtomicU32, on_edit: impl FnOnce()) {
    use iced::futures::StreamExt;

    let result = async {
        let proxy = notification_proxy().await?;
        // A escuta começa antes do envio para não perder um clique imediato.
        let mut signals = proxy.receive_all_signals().await?;
        let id = send_copied(&proxy).await?;
        sent.store(id, Ordering::SeqCst);
        while let Some(signal) = signals.next().await {
            match signal.header().member().map(|m| m.as_str()) {
                Some("ActionInvoked") => {
                    let (target, _action): (u32, String) = signal.body().deserialize()?;
                    if target == id {
                        return Ok(true);
                    }
                }
                Some("NotificationClosed") => {
                    let (target, _reason): (u32, u32) = signal.body().deserialize()?;
                    if target == id {
                        break;
                    }
                }
                _ => {}
            }
        }
        Ok::<bool, zbus::Error>(false)
    }
    .await;

    match result {
        Ok(true) => on_edit(),
        Ok(false) => {}
        Err(err) => warn!(error = %err, "failed to notify about the copied snip"),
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
