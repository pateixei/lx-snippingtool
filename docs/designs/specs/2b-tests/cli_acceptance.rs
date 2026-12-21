//! Módulo: `cli_acceptance`
//! Objetivos: Testes de aceite da tarefa 2B.7, compilados como submódulo de `cli`
//! (`#[cfg(test)] #[path = "tests/cli_acceptance.rs"] mod cli_acceptance;`): parsing de `Cli` com
//! `--home`, `--private`, `--timing` opcional e `--delay` restrito, preservação das flags e
//! ações atuais e tradução para `LaunchArgs`.
//! Principais itens: testes de `Cli`, `Cli::launch_args`, `CliMode`, `CliTiming` e `CliAfter`.
//! Última alteração: 2026-12-21

use std::path::PathBuf;

use clap::Parser;
use lx_snip_core::capture::CaptureTiming;
use lx_snip_core::config::{CaptureMode, TimingPreference};
use lx_snip_core::delivery::AfterCapture;
use lx_snip_core::launch::LaunchArgs;

use super::{Cli, CliTiming};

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
fn no_arguments_means_no_overrides() {
    assert_eq!(launch(&[]), LaunchArgs::default());
}

#[test]
fn timing_is_optional_now() {
    assert_eq!(launch(&[]).timing, None);
    assert_eq!(
        launch(&["--timing", "auto"]).timing,
        Some(TimingPreference::Auto)
    );
    assert_eq!(
        launch(&["--timing", "frozen"]).timing,
        Some(TimingPreference::Frozen)
    );
    assert_eq!(
        launch(&["--timing", "live"]).timing,
        Some(TimingPreference::Live)
    );
}

#[test]
fn gnome_shortcut_command_is_unchanged() {
    assert_eq!(
        launch(&["--mode", "rect", "--timing", "live", "--quick"]),
        LaunchArgs {
            mode: Some(CaptureMode::Rect),
            timing: Some(TimingPreference::Live),
            quick: true,
            ..LaunchArgs::default()
        }
    );
}

#[test]
fn desktop_actions_still_parse() {
    assert_eq!(
        launch(&["--mode", "rect"]),
        LaunchArgs {
            mode: Some(CaptureMode::Rect),
            ..LaunchArgs::default()
        }
    );
    assert_eq!(
        launch(&["--history"]),
        LaunchArgs {
            history: true,
            ..LaunchArgs::default()
        }
    );
}

#[test]
fn every_mode_maps_to_the_core_mode() {
    for (raw, mode) in [
        ("rect", CaptureMode::Rect),
        ("freeform", CaptureMode::Freeform),
        ("window", CaptureMode::Window),
        ("full", CaptureMode::Fullscreen),
        ("record", CaptureMode::Record),
    ] {
        assert_eq!(launch(&["--mode", raw]).mode, Some(mode), "{raw}");
    }
}

#[test]
fn after_and_quick_and_private_are_forwarded() {
    assert_eq!(
        launch(&["--after", "copy-edit", "--quick", "--private"]),
        LaunchArgs {
            after: Some(AfterCapture::CopyEdit),
            quick: true,
            private: true,
            ..LaunchArgs::default()
        }
    );
    assert_eq!(launch(&["--after", "copy"]).after, Some(AfterCapture::Copy));
    assert_eq!(launch(&["--after", "edit"]).after, Some(AfterCapture::Edit));
}

#[test]
fn valid_delays_are_accepted() {
    for raw in ["0", "3", "5", "10"] {
        assert_eq!(
            launch(&["--delay", raw]).delay_secs,
            Some(raw.parse::<u8>().unwrap())
        );
    }
}

#[test]
fn invalid_delays_are_rejected_with_a_clear_message() {
    for raw in ["7", "1", "abc", "300", "-3"] {
        let err = match parse(&["--delay", raw]) {
            Ok(cli) => panic!("--delay {raw} was accepted: {cli:?}"),
            Err(err) => err,
        };
        if raw != "-3" {
            assert!(
                err.to_string().contains("atraso inválido"),
                "--delay {raw}: {err}"
            );
        }
    }
}

#[test]
fn home_is_accepted_alone_and_with_private_or_tray() {
    assert_eq!(
        launch(&["--home"]),
        LaunchArgs {
            home: true,
            ..LaunchArgs::default()
        }
    );
    assert_eq!(
        launch(&["--home", "--private"]),
        LaunchArgs {
            home: true,
            private: true,
            ..LaunchArgs::default()
        }
    );
    assert!(parse(&["--home", "--tray"]).is_ok());
}

#[test]
fn home_conflicts_with_capture_editor_and_history_flags() {
    for args in [
        &["--home", "--mode", "rect"][..],
        &["--home", "--delay", "3"],
        &["--home", "--timing", "live"],
        &["--home", "--quick"],
        &["--home", "--after", "copy"],
        &["--home", "--history"],
        &["--home", "--editor", "a.png"],
    ] {
        assert!(parse(args).is_err(), "{args:?} should be rejected");
    }
}

#[test]
fn editor_and_history_keep_their_existing_conflicts() {
    for args in [
        &["--editor", "a.png", "--timing", "live"][..],
        &["--editor", "a.png", "--quick"],
        &["--editor", "a.png", "--after", "copy"],
        &["--history", "--timing", "frozen"],
        &["--history", "--quick"],
        &["--history", "--after", "edit"],
    ] {
        assert!(parse(args).is_err(), "{args:?} should be rejected");
    }
}

#[test]
fn editor_from_stdin_and_from_a_file() {
    assert_eq!(launch(&["--editor", "-"]).editor, Some(PathBuf::from("-")));
    assert_eq!(
        launch(&["--editor", "/tmp/a.png", "--private"]),
        LaunchArgs {
            editor: Some(PathBuf::from("/tmp/a.png")),
            private: true,
            ..LaunchArgs::default()
        }
    );
}

#[test]
fn other_flags_keep_working_and_do_not_leak_into_launch_args() {
    let cli = parse(&["--tray", "--mode", "freeform", "--delay", "5"]).unwrap();
    assert!(cli.tray);
    assert_eq!(
        cli.launch_args(),
        LaunchArgs {
            mode: Some(CaptureMode::Freeform),
            delay_secs: Some(5),
            ..LaunchArgs::default()
        }
    );
    assert!(parse(&["--install-shortcut"]).unwrap().install_shortcut);
    assert!(parse(&["--prototype-live"]).unwrap().prototype_live);
    let holder = parse(&[
        "--hold-clipboard",
        "--hold-notify",
        "/x.png",
        "--hold-offer-edit",
    ])
    .unwrap();
    assert!(holder.hold_clipboard);
    assert_eq!(holder.hold_notify, Some(PathBuf::from("/x.png")));
    assert!(holder.hold_offer_edit);
    assert_eq!(holder.launch_args(), LaunchArgs::default());
}

#[test]
fn hidden_holder_flags_still_require_hold_clipboard() {
    assert!(parse(&["--hold-notify", "/x.png"]).is_err());
    assert!(parse(&["--hold-offer-edit"]).is_err());
}

#[test]
fn cli_timing_converts_to_both_core_types() {
    assert_eq!(
        TimingPreference::from(CliTiming::Auto),
        TimingPreference::Auto
    );
    assert_eq!(
        TimingPreference::from(CliTiming::Live),
        TimingPreference::Live
    );
    assert_eq!(
        TimingPreference::from(CliTiming::Frozen),
        TimingPreference::Frozen
    );
    assert_eq!(CaptureTiming::from(CliTiming::Live), CaptureTiming::Live);
    assert_eq!(
        CaptureTiming::from(CliTiming::Frozen),
        CaptureTiming::Frozen
    );
    assert_eq!(CaptureTiming::from(CliTiming::Auto), CaptureTiming::Auto);
}
