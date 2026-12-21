//! Módulo: `cli_settings_acceptance`
//! Objetivos: Testes de aceite da tarefa 2C.2, compilados como submódulo de `cli`
//! (`#[cfg(test)] #[path = "tests/cli_settings_acceptance.rs"] mod cli_settings_acceptance;`):
//! parsing de `--settings` sozinho e com `--home`/`--private`/`--tray`, conflitos com as flags de
//! captura, editor e histórico, tradução para `LaunchArgs` e ida e volta dos argumentos do processo
//! filho (`settings_command_args`) até `LaunchIntent::Settings`.
//! Principais itens: testes de `Cli`, `Cli::launch_args`, `plan_launch` e `settings_command_args`.
//! Última alteração: 2026-12-21

use clap::{CommandFactory, Parser};
use lx_snip_core::launch::{plan_launch, settings_command_args, LaunchArgs, LaunchIntent};

use super::Cli;

/// Faz o parsing de `args` precedidos do nome do executável.
/// Input: argumentos sem o nome do programa | Output: `Cli` ou o erro do `clap`.
fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
    Cli::try_parse_from(std::iter::once("lx-snippingtool").chain(args.iter().copied()))
}

/// Faz o parsing e devolve `LaunchArgs`, falhando o teste se o `clap` recusar.
/// Input: argumentos sem o nome do programa | Output: `LaunchArgs`.
fn launch(args: &[&str]) -> LaunchArgs {
    match parse(args) {
        Ok(cli) => cli.launch_args(),
        Err(err) => panic!("{args:?} was rejected: {err}"),
    }
}

#[test]
fn settings_is_accepted_alone() {
    assert_eq!(
        launch(&["--settings"]),
        LaunchArgs {
            settings: true,
            ..LaunchArgs::default()
        }
    );
}

#[test]
fn settings_is_accepted_with_home_private_and_tray() {
    assert_eq!(
        launch(&["--home", "--settings"]),
        LaunchArgs {
            home: true,
            settings: true,
            ..LaunchArgs::default()
        }
    );
    assert_eq!(
        launch(&["--settings", "--private"]),
        LaunchArgs {
            settings: true,
            private: true,
            ..LaunchArgs::default()
        }
    );
    assert!(parse(&["--settings", "--tray"]).is_ok());
}

#[test]
fn home_without_settings_keeps_settings_off() {
    assert!(!launch(&["--home"]).settings);
    assert!(!launch(&[]).settings);
}

#[test]
fn settings_conflicts_with_capture_editor_and_history_flags() {
    for args in [
        &["--settings", "--mode", "rect"][..],
        &["--settings", "--delay", "3"],
        &["--settings", "--timing", "live"],
        &["--settings", "--quick"],
        &["--settings", "--after", "copy"],
        &["--settings", "--history"],
        &["--settings", "--editor", "a.png"],
        &["--home", "--settings", "--mode", "rect"],
    ] {
        assert!(parse(args).is_err(), "{args:?} should be rejected");
    }
}

#[test]
fn settings_plans_to_the_settings_intent() {
    for args in [&["--settings"][..], &["--home", "--settings"]] {
        let plan = match plan_launch(&launch(args)) {
            Ok(plan) => plan,
            Err(err) => panic!("{args:?}: {err}"),
        };
        assert_eq!(plan.intent, LaunchIntent::Settings, "{args:?}");
    }
}

#[test]
fn child_process_arguments_parse_back_to_settings() {
    for private in [false, true] {
        let raw = settings_command_args(private);
        let refs: Vec<&str> = raw.iter().map(String::as_str).collect();
        let args = launch(&refs);
        assert!(args.home && args.settings, "{raw:?}");
        assert_eq!(args.private, private, "{raw:?}");
        let plan = match plan_launch(&args) {
            Ok(plan) => plan,
            Err(err) => panic!("{raw:?}: {err}"),
        };
        assert_eq!(plan.intent, LaunchIntent::Settings);
        assert_eq!(plan.private_override, private.then_some(true));
    }
}

#[test]
fn help_lists_the_settings_flag() {
    let help = Cli::command().render_long_help().to_string();
    assert!(help.contains("--settings"), "{help}");
}
