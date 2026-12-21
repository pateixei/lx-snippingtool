//! Módulo: `shortcut_setup_acceptance`
//! Objetivos: Testes de aceite da tarefa 2D.9, compilados como submódulo de `shortcut_setup`
//! (`#[cfg(test)] #[path = "tests/shortcut_setup_acceptance.rs"] mod
//! shortcut_setup_acceptance;`, módulo que só existe no Linux): flags `--install-shortcut` e
//! `--uninstall-shortcut`, mensagens e códigos de saída de cada resultado do núcleo e remoção da
//! antiga gravação às cegas de `main.rs`.
//! Principais itens: testes de `Cli`, `outcome_message` e do texto-fonte de `main.rs`.
//! Última alteração: 2026-12-21

use clap::Parser;
use lx_snip_core::shortcuts::ShortcutOutcome;

use super::outcome_message;
use crate::cli::Cli;

/// Faz o parsing de `args` precedidos do nome do executável.
/// Input: argumentos sem o nome do programa | Output: `Cli` ou o erro do `clap`.
fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
    Cli::try_parse_from(std::iter::once("lx-snippingtool").chain(args.iter().copied()))
}

#[test]
fn flags_parse_and_conflict() {
    let cli = parse(&["--uninstall-shortcut"]).unwrap();
    assert!(cli.uninstall_shortcut && !cli.install_shortcut);
    let cli = parse(&["--install-shortcut"]).unwrap();
    assert!(cli.install_shortcut && !cli.uninstall_shortcut);
    assert!(parse(&["--install-shortcut", "--uninstall-shortcut"]).is_err());
}

#[test]
fn messages_and_exit_codes() {
    let (msg, code) = outcome_message(&ShortcutOutcome::Installed {
        command: "/x/lx --mode rect".into(),
    });
    assert_eq!(code, 0);
    assert!(
        msg.contains("/x/lx --mode rect") && msg.contains("--uninstall-shortcut"),
        "{msg}"
    );

    let (msg, code) = outcome_message(&ShortcutOutcome::AlreadyInstalled {
        command: "/x/lx --mode rect".into(),
    });
    assert_eq!(code, 0);
    assert!(msg.contains("/x/lx --mode rect"), "{msg}");

    let (msg, code) = outcome_message(&ShortcutOutcome::KeptUserCommand {
        command: "/y/lx --quick".into(),
    });
    assert_eq!(code, 0);
    assert!(
        msg.contains("/y/lx --quick") && msg.contains("--uninstall-shortcut"),
        "{msg}"
    );

    let (msg, code) = outcome_message(&ShortcutOutcome::Conflict {
        owner: "Flameshot".into(),
    });
    assert_eq!(code, 1);
    assert!(msg.contains("Flameshot"), "{msg}");

    let (msg, code) = outcome_message(&ShortcutOutcome::Removed {
        command: "/y/lx --quick".into(),
    });
    assert_eq!(code, 0);
    assert!(msg.contains("/y/lx --quick"), "{msg}");

    let (_, code) = outcome_message(&ShortcutOutcome::NotInstalled);
    assert_eq!(code, 0);
}

#[test]
fn main_no_longer_writes_gsettings_directly() {
    let main = include_str!("../main.rs");
    assert!(!main.contains("fn install_gnome_shortcut"));
    assert!(!main.contains("\"custom-keybindings\""));
    assert!(main.contains("shortcut_setup::run_install_shortcut()"));
    assert!(main.contains("shortcut_setup::run_uninstall_shortcut()"));
    let setup = include_str!("../shortcut_setup.rs");
    assert!(setup.contains("impl GSettings for GsettingsCli"));
}
