//! Módulo: `launch_tests`
//! Objetivos: Testes de aceite da tarefa 2B.2: tradução dos argumentos de linha de comando em uma
//! intenção de lançamento (tela inicial, histórico, editor ou captura), conflitos de `--home`,
//! validação de `--delay` e montagem dos argumentos da captura disparada pela tela inicial.
//! Principais itens: testes de `LaunchArgs`, `LaunchIntent`, `LaunchPlan`, `LaunchError`,
//! `plan_launch`, `parse_delay_arg`, `mode_cli_name`, `CaptureCommand` e `capture_command_args`.
//! Última alteração: 2026-12-21

use std::path::PathBuf;

use lx_snip_core::config::{AppConfig, CaptureMode, TimingPreference};
use lx_snip_core::delivery::{AfterCapture, EntryPoint};
use lx_snip_core::launch::{
    capture_command_args, mode_cli_name, parse_delay_arg, plan_launch, CaptureCommand, LaunchArgs,
    LaunchError, LaunchIntent, LaunchPlan,
};
use lx_snip_core::settings::{resolve_launch, EntryDefaults, LaunchOverrides};

/// Converte uma lista de `&str` em `Vec<String>` para comparar argumentos.
/// Input: `items` | Output: vetor de `String`.
fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

/// Extrai `overrides` e `entry` de um plano de captura ou falha o teste.
/// Input: `plan` | Output: `(LaunchOverrides, EntryDefaults)`.
fn capture_parts(plan: &LaunchPlan) -> (LaunchOverrides, EntryDefaults) {
    match &plan.intent {
        LaunchIntent::Capture { overrides, entry } => (*overrides, *entry),
        other => panic!("expected a capture intent, got {other:?}"),
    }
}

#[test]
fn launch_args_default_is_all_empty() {
    let args = LaunchArgs::default();
    assert_eq!(args.mode, None);
    assert_eq!(args.delay_secs, None);
    assert_eq!(args.timing, None);
    assert_eq!(args.after, None);
    assert!(!args.quick);
    assert!(!args.private);
    assert!(!args.home);
    assert!(!args.history);
    assert_eq!(args.editor, None);
}

#[test]
fn no_arguments_is_a_capture_with_window_origin_and_no_overrides() {
    let plan = plan_launch(&LaunchArgs::default()).unwrap();
    assert_eq!(plan.private_override, None);
    assert_eq!(
        plan.intent,
        LaunchIntent::Capture {
            overrides: LaunchOverrides::default(),
            entry: EntryDefaults::default(),
        }
    );
}

#[test]
fn gnome_shortcut_keeps_its_behaviour() {
    // Atalho instalado: `--mode rect --timing live --quick`.
    let args = LaunchArgs {
        mode: Some(CaptureMode::Rect),
        timing: Some(TimingPreference::Live),
        quick: true,
        ..LaunchArgs::default()
    };
    let plan = plan_launch(&args).unwrap();
    let (overrides, entry) = capture_parts(&plan);
    assert_eq!(
        overrides,
        LaunchOverrides {
            mode: Some(CaptureMode::Rect),
            timing: Some(TimingPreference::Live),
            ..LaunchOverrides::default()
        }
    );
    assert_eq!(
        entry,
        EntryDefaults {
            origin: EntryPoint::Quick,
            ..EntryDefaults::default()
        }
    );
    // Preferências não mudam o que o atalho pediu explicitamente.
    let prefs = AppConfig {
        default_mode: CaptureMode::Window,
        timing: TimingPreference::Frozen,
        after_capture: Some(AfterCapture::Edit),
        ..AppConfig::default()
    };
    let resolved = resolve_launch(&overrides, &entry, &prefs);
    assert_eq!(resolved.mode, CaptureMode::Rect);
    assert_eq!(resolved.timing, TimingPreference::Live);
    assert_eq!(resolved.origin, EntryPoint::Quick);
    assert_eq!(resolved.after, None);
}

#[test]
fn every_capture_flag_becomes_an_override() {
    let args = LaunchArgs {
        mode: Some(CaptureMode::Freeform),
        delay_secs: Some(5),
        timing: Some(TimingPreference::Frozen),
        after: Some(AfterCapture::CopyEdit),
        private: true,
        ..LaunchArgs::default()
    };
    let plan = plan_launch(&args).unwrap();
    assert_eq!(plan.private_override, Some(true));
    let (overrides, entry) = capture_parts(&plan);
    assert_eq!(
        overrides,
        LaunchOverrides {
            mode: Some(CaptureMode::Freeform),
            delay_secs: Some(5),
            timing: Some(TimingPreference::Frozen),
            after: Some(AfterCapture::CopyEdit),
            private: Some(true),
        }
    );
    assert_eq!(entry.origin, EntryPoint::Window);
    assert_eq!(entry.mode, None);
    assert_eq!(entry.delay_secs, None);
    assert_eq!(entry.timing, None);
    assert_eq!(entry.after, None);
}

#[test]
fn absent_timing_lets_preferences_decide() {
    let plan = plan_launch(&LaunchArgs::default()).unwrap();
    let (overrides, entry) = capture_parts(&plan);
    let prefs = AppConfig {
        timing: TimingPreference::Frozen,
        ..AppConfig::default()
    };
    assert_eq!(
        resolve_launch(&overrides, &entry, &prefs).timing,
        TimingPreference::Frozen
    );
}

#[test]
fn private_flag_absent_is_no_override() {
    let plan = plan_launch(&LaunchArgs::default()).unwrap();
    assert_eq!(plan.private_override, None);
    let (overrides, _) = capture_parts(&plan);
    assert_eq!(overrides.private, None);
}

#[test]
fn home_alone_and_with_private_is_accepted() {
    let home = LaunchArgs {
        home: true,
        ..LaunchArgs::default()
    };
    assert_eq!(
        plan_launch(&home).unwrap(),
        LaunchPlan {
            intent: LaunchIntent::Home,
            private_override: None,
        }
    );
    let private_home = LaunchArgs {
        home: true,
        private: true,
        ..LaunchArgs::default()
    };
    assert_eq!(
        plan_launch(&private_home).unwrap(),
        LaunchPlan {
            intent: LaunchIntent::Home,
            private_override: Some(true),
        }
    );
}

#[test]
fn home_conflicts_report_the_first_flag_in_the_documented_order() {
    let base = LaunchArgs {
        home: true,
        ..LaunchArgs::default()
    };
    let cases: Vec<(LaunchArgs, &str)> = vec![
        (
            LaunchArgs {
                editor: Some(PathBuf::from("a.png")),
                ..base.clone()
            },
            "--editor",
        ),
        (
            LaunchArgs {
                history: true,
                ..base.clone()
            },
            "--history",
        ),
        (
            LaunchArgs {
                mode: Some(CaptureMode::Rect),
                ..base.clone()
            },
            "--mode",
        ),
        (
            LaunchArgs {
                quick: true,
                ..base.clone()
            },
            "--quick",
        ),
        (
            LaunchArgs {
                after: Some(AfterCapture::Copy),
                ..base.clone()
            },
            "--after",
        ),
        (
            LaunchArgs {
                timing: Some(TimingPreference::Auto),
                ..base.clone()
            },
            "--timing",
        ),
        (
            LaunchArgs {
                delay_secs: Some(0),
                ..base.clone()
            },
            "--delay",
        ),
        (
            // Vários conflitos: vale o primeiro da ordem documentada.
            LaunchArgs {
                history: true,
                mode: Some(CaptureMode::Window),
                delay_secs: Some(3),
                ..base.clone()
            },
            "--history",
        ),
    ];
    for (args, flag) in cases {
        assert_eq!(
            plan_launch(&args),
            Err(LaunchError::HomeConflict(flag)),
            "{args:?}"
        );
    }
}

#[test]
fn home_conflict_message_names_the_flag() {
    assert_eq!(
        LaunchError::HomeConflict("--mode").to_string(),
        "--home cannot be combined with --mode"
    );
}

#[test]
fn editor_wins_over_history_and_ignores_capture_flags() {
    let args = LaunchArgs {
        editor: Some(PathBuf::from("/tmp/x.png")),
        history: true,
        mode: Some(CaptureMode::Window),
        private: true,
        ..LaunchArgs::default()
    };
    assert_eq!(
        plan_launch(&args).unwrap(),
        LaunchPlan {
            intent: LaunchIntent::Editor(PathBuf::from("/tmp/x.png")),
            private_override: Some(true),
        }
    );
}

#[test]
fn editor_from_stdin_is_kept_verbatim() {
    let args = LaunchArgs {
        editor: Some(PathBuf::from("-")),
        ..LaunchArgs::default()
    };
    assert_eq!(
        plan_launch(&args).unwrap().intent,
        LaunchIntent::Editor(PathBuf::from("-"))
    );
}

#[test]
fn history_without_editor_opens_history() {
    let args = LaunchArgs {
        history: true,
        ..LaunchArgs::default()
    };
    assert_eq!(
        plan_launch(&args).unwrap(),
        LaunchPlan {
            intent: LaunchIntent::History,
            private_override: None,
        }
    );
}

#[test]
fn invalid_delay_is_rejected_only_for_captures() {
    let bad = LaunchArgs {
        delay_secs: Some(7),
        ..LaunchArgs::default()
    };
    assert_eq!(plan_launch(&bad), Err(LaunchError::InvalidDelay(7)));
    assert_eq!(
        LaunchError::InvalidDelay(7).to_string(),
        "invalid delay: 7 (use 0, 3, 5 or 10)"
    );
    for valid in [0u8, 3, 5, 10] {
        let args = LaunchArgs {
            delay_secs: Some(valid),
            ..LaunchArgs::default()
        };
        let (overrides, _) = capture_parts(&plan_launch(&args).unwrap());
        assert_eq!(overrides.delay_secs, Some(valid));
    }
    let history = LaunchArgs {
        history: true,
        delay_secs: Some(7),
        ..LaunchArgs::default()
    };
    assert_eq!(plan_launch(&history).unwrap().intent, LaunchIntent::History);
}

#[test]
fn parse_delay_arg_accepts_only_the_valid_delays() {
    assert_eq!(parse_delay_arg("0"), Ok(0));
    assert_eq!(parse_delay_arg("3"), Ok(3));
    assert_eq!(parse_delay_arg("5"), Ok(5));
    assert_eq!(parse_delay_arg("10"), Ok(10));
    assert_eq!(
        parse_delay_arg("7"),
        Err("atraso inválido '7': use 0, 3, 5 ou 10".to_string())
    );
    assert_eq!(
        parse_delay_arg("abc"),
        Err("atraso inválido 'abc': use 0, 3, 5 ou 10".to_string())
    );
    assert_eq!(
        parse_delay_arg(""),
        Err("atraso inválido '': use 0, 3, 5 ou 10".to_string())
    );
    assert!(parse_delay_arg(" 3").is_err());
    assert!(parse_delay_arg("300").is_err());
    assert!(parse_delay_arg("-3").is_err());
}

#[test]
fn mode_cli_names_match_the_existing_cli() {
    assert_eq!(mode_cli_name(CaptureMode::Rect), "rect");
    assert_eq!(mode_cli_name(CaptureMode::Freeform), "freeform");
    assert_eq!(mode_cli_name(CaptureMode::Window), "window");
    assert_eq!(mode_cli_name(CaptureMode::Fullscreen), "full");
    assert_eq!(mode_cli_name(CaptureMode::Record), "record");
}

#[test]
fn capture_command_args_for_snips_always_carry_the_delay() {
    let cmd = CaptureCommand {
        mode: CaptureMode::Rect,
        delay_secs: 0,
        private: false,
    };
    assert_eq!(
        capture_command_args(&cmd),
        strings(&["--mode", "rect", "--delay", "0"])
    );
    let cmd = CaptureCommand {
        mode: CaptureMode::Fullscreen,
        delay_secs: 10,
        private: true,
    };
    assert_eq!(
        capture_command_args(&cmd),
        strings(&["--mode", "full", "--delay", "10", "--private"])
    );
}

#[test]
fn capture_command_args_for_recording_skip_the_delay() {
    let cmd = CaptureCommand {
        mode: CaptureMode::Record,
        delay_secs: 5,
        private: false,
    };
    assert_eq!(capture_command_args(&cmd), strings(&["--mode", "record"]));
    let cmd = CaptureCommand {
        mode: CaptureMode::Record,
        delay_secs: 0,
        private: true,
    };
    assert_eq!(
        capture_command_args(&cmd),
        strings(&["--mode", "record", "--private"])
    );
}

#[test]
fn capture_command_args_never_request_quick_or_timing() {
    for mode in [
        CaptureMode::Rect,
        CaptureMode::Freeform,
        CaptureMode::Window,
        CaptureMode::Fullscreen,
        CaptureMode::Record,
    ] {
        let args = capture_command_args(&CaptureCommand {
            mode,
            delay_secs: 3,
            private: false,
        });
        assert!(!args.iter().any(|a| a == "--quick"), "{args:?}");
        assert!(!args.iter().any(|a| a == "--timing"), "{args:?}");
        assert!(!args.iter().any(|a| a == "--home"), "{args:?}");
    }
}
