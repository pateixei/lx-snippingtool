//! Módulo: `shortcut_setup`
//! Objetivos: Executar `--install-shortcut` e `--uninstall-shortcut` no Linux com a lógica de
//! `lx_snip_core::shortcuts`: no GNOME grava ou remove o atalho por `gsettings` sem sobrescrever
//! nada do usuário; no KDE e nos demais ambientes só imprime instruções.
//! Principais itens: `GsettingsCli`, `outcome_message`, `run_install_shortcut` e
//! `run_uninstall_shortcut`.
//! Última alteração: 2026-12-21

use std::process::Command;

use lx_snip_core::shortcuts::{
    install_gnome_shortcut, manual_instructions, shortcut_backend, shortcut_command,
    uninstall_gnome_shortcut, GSettings, ShortcutBackend, ShortcutOutcome,
};

/// Executa o comando `gsettings` como adaptador real do contrato do núcleo.
/// Armazena: nenhum campo | Principais métodos: `get`, `set` e `reset` via `GSettings`.
pub struct GsettingsCli;

/// Executa `gsettings` e converte seu resultado em texto legível.
/// Input: `args` com os argumentos do `gsettings` | Output: stdout aparado ou stderr de erro.
fn run_gsettings(args: &[&str]) -> Result<String, String> {
    let output = Command::new("gsettings")
        .args(args)
        .output()
        .map_err(|e| format!("failed to run gsettings: {e}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

impl GSettings for GsettingsCli {
    /// Lê uma chave GSettings pelo executável do sistema.
    /// Input: `schema` com o esquema e `key` com a chave | Output: valor em texto ou erro.
    fn get(&mut self, schema: &str, key: &str) -> Result<String, String> {
        run_gsettings(&["get", schema, key])
    }

    /// Grava uma chave GSettings com o valor GVariant fornecido pelo núcleo.
    /// Input: `schema`, `key` e `value` com o texto GVariant | Output: sucesso ou erro.
    fn set(&mut self, schema: &str, key: &str, value: &str) -> Result<(), String> {
        run_gsettings(&["set", schema, key, value]).map(|_| ())
    }

    /// Restaura uma chave GSettings ao valor padrão.
    /// Input: `schema` com o esquema e `key` com a chave | Output: sucesso ou erro.
    fn reset(&mut self, schema: &str, key: &str) -> Result<(), String> {
        run_gsettings(&["reset", schema, key]).map(|_| ())
    }
}

/// Converte um resultado do núcleo em mensagem de terminal e código de saída.
/// Input: `outcome` com o resultado da instalação ou remoção | Output: mensagem e código.
pub fn outcome_message(outcome: &ShortcutOutcome) -> (String, i32) {
    match outcome {
        ShortcutOutcome::Installed { command } => (
            format!(
                "Registered Ctrl+Shift+S -> {command}\nUndo with: lx-snippingtool --uninstall-shortcut"
            ),
            0,
        ),
        ShortcutOutcome::AlreadyInstalled { command } => (
            format!("Ctrl+Shift+S is already registered -> {command}"),
            0,
        ),
        ShortcutOutcome::KeptUserCommand { command } => (
            format!(
                "Kept your customized shortcut -> {command}\nTo replace it, run lx-snippingtool --uninstall-shortcut and then --install-shortcut."
            ),
            0,
        ),
        ShortcutOutcome::Conflict { owner } => (
            format!(
                "Ctrl+Shift+S is already used by \"{owner}\"; nothing was changed. Free that shortcut or pick another key in Settings > Keyboard."
            ),
            1,
        ),
        ShortcutOutcome::Removed { command } => (
            format!("Removed the Ctrl+Shift+S shortcut (it ran: {command})"),
            0,
        ),
        ShortcutOutcome::NotInstalled => {
            ("No lx-snippingtool shortcut to remove.".to_string(), 0)
        }
    }
}

/// Identifica o backend de atalho do ambiente de desktop atual.
/// Input: nenhum | Output: backend GNOME, KDE ou manual.
fn current_backend() -> ShortcutBackend {
    shortcut_backend(std::env::var("XDG_CURRENT_DESKTOP").ok().as_deref())
}

/// Instala o atalho global no GNOME ou apresenta instruções para outros ambientes.
/// Input: nenhum | Output: mensagem de terminal e código de saída.
pub fn run_install_shortcut() -> (String, i32) {
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(err) => return (format!("Failed to register shortcut: {err}"), 1),
    };
    let command = shortcut_command(&exe.display().to_string());
    let backend = current_backend();
    if backend != ShortcutBackend::Gnome {
        return (manual_instructions(backend, &command), 0);
    }
    match install_gnome_shortcut(&mut GsettingsCli, &command) {
        Ok(outcome) => outcome_message(&outcome),
        Err(err) => (format!("Failed to register shortcut: {err}"), 1),
    }
}

/// Remove o atalho global do GNOME ou explica a remoção manual nos demais ambientes.
/// Input: nenhum | Output: mensagem de terminal e código de saída.
pub fn run_uninstall_shortcut() -> (String, i32) {
    if current_backend() != ShortcutBackend::Gnome {
        return (
            "Automatic removal is only available on GNOME; remove the shortcut in your desktop settings."
                .to_string(),
            0,
        );
    }
    match uninstall_gnome_shortcut(&mut GsettingsCli) {
        Ok(outcome) => outcome_message(&outcome),
        Err(err) => (format!("Failed to remove shortcut: {err}"), 1),
    }
}

#[cfg(test)]
#[path = "tests/shortcut_setup_acceptance.rs"]
mod shortcut_setup_acceptance;
