//! Módulo: `holder`
//! Objetivos: Dar um único responsável a cada cópia no Linux: um processo separado (`--hold-clipboard`) que recebe o PNG, confirma que assumiu a área de transferência, oferece "Edit" na notificação e encerra quando outra cópia o substitui. Nada é republicado ao fechar a interface.
//! Principais itens: `spawn`, `run`, `wait_ready`
//! Última alteração: 2026-12-19

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

use tracing::warn;

use crate::clipboard::hold_png;
use crate::notification;

/// Linha que o processo responsável escreve ao assumir a área de transferência.
const READY: &str = "lx-clipboard-ready";

/// Prazo para o processo responsável confirmar a cópia.
const READY_TIMEOUT: Duration = Duration::from_secs(5);

/// Aguarda a confirmação, ignorando linhas de log, e continua drenando a saída.
/// Input: `output` do processo filho e `timeout` | Output: `true` se a confirmação chegou.
fn wait_ready(output: impl Read + Send + 'static, timeout: Duration) -> bool {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(output).lines() {
            match line {
                Ok(line) if line == READY => {
                    let _ = sender.send(());
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
    });
    receiver.recv_timeout(timeout).is_ok()
}

/// Entrega o PNG a um novo processo responsável e espera ele assumir a área de transferência.
/// Input: `png`, `notify_path` (captura no histórico) e `offer_edit` (editar a partir da memória) |
/// Output: `Ok(())` somente com a cópia confirmada.
pub fn spawn(png: &[u8], notify_path: Option<&Path>, offer_edit: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut command = Command::new(exe);
    command.arg("--hold-clipboard");
    if let Some(path) = notify_path {
        command.arg("--hold-notify").arg(path);
    }
    if offer_edit {
        command.arg("--hold-offer-edit");
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        // Grupo próprio: `Ctrl+C` no terminal não pode apagar o que acabou de ser copiado.
        .process_group(0)
        .spawn()
        .map_err(|e| format!("failed to start clipboard holder: {e}"))?;

    let sent = child
        .stdin
        .take()
        .ok_or_else(|| "clipboard holder has no stdin".to_string())
        .and_then(|mut stdin| stdin.write_all(png).map_err(|e| e.to_string()));
    let ready = sent.is_ok()
        && child
            .stdout
            .take()
            .is_some_and(|stdout| wait_ready(stdout, READY_TIMEOUT));
    if !ready {
        let _ = child.kill();
    }
    // Recolhe o filho se ele terminar enquanto esta interface continuar aberta.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    if ready {
        Ok(())
    } else {
        Err("clipboard holder did not confirm the copy".to_string())
    }
}

/// Corpo do processo responsável: lê o PNG, assume a área de transferência e a mantém.
/// Input: `notify_path` e `offer_edit`; PNG pela entrada padrão | Output: retorna quando outra cópia o substitui.
pub fn run(notify_path: Option<PathBuf>, offer_edit: bool) -> Result<(), String> {
    let mut png = Vec::new();
    std::io::stdin()
        .lock()
        .read_to_end(&mut png)
        .map_err(|e| format!("failed to read image: {e}"))?;
    if png.is_empty() {
        return Err("no image to copy".to_string());
    }

    let runtime = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    let memory_edit = Arc::new(AtomicU32::new(0));
    let for_notification = offer_edit.then(|| png.clone());
    let result = hold_png(png, || {
        // Só se anuncia a cópia depois de assumida.
        let mut stdout = std::io::stdout().lock();
        let _ = writeln!(stdout, "{READY}").and_then(|()| stdout.flush());
        if let Some(path) = notify_path {
            runtime.spawn(notification::notify_and_listen_for_edit(path));
        } else if let Some(copy) = for_notification {
            runtime.spawn(notification::notify_and_listen_for_edit_in_memory(
                memory_edit.clone(),
                copy,
            ));
        }
    });
    // Sem o conteúdo em memória, a ação "Edit" não pode continuar oferecida.
    runtime.block_on(notification::withdraw(memory_edit.load(Ordering::SeqCst)));
    result.map_err(|err| {
        warn!(error = %err, "clipboard holder failed");
        err.to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_ready_line_confirms_the_copy() {
        let confirmed = std::io::Cursor::new(format!("some log\n{READY}\n"));
        assert!(wait_ready(confirmed, Duration::from_secs(2)));
        let failed = std::io::Cursor::new("some log\n".to_string());
        assert!(!wait_ready(failed, Duration::from_secs(2)));
    }
}
