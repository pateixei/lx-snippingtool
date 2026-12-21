//! Módulo: `launch_settings_tests`
//! Objetivos: Testes de aceite da tarefa 2C.1: a flag `--settings` (sozinha ou com `--home`) vira a
//! intenção `LaunchIntent::Settings`, com os mesmos conflitos de `--home` e mensagem própria, e
//! `settings_command_args` monta os argumentos do processo filho aberto pelo botão Ajustes do
//! editor, sem mudar o comportamento já existente de `--home`.
//! Principais itens: testes de `LaunchArgs::settings`, `LaunchIntent::Settings`,
//! `LaunchError::SettingsConflict`, `plan_launch` e `settings_command_args`.
//! Última alteração: 2026-12-21

use std::path::PathBuf;

use lx_snip_core::config::{CaptureMode, TimingPreference};
use lx_snip_core::delivery::AfterCapture;
use lx_snip_core::launch::{
    plan_launch, settings_command_args, LaunchArgs, LaunchError, LaunchIntent, LaunchPlan,
};

/// Converte uma lista de `&str` em `Vec<String>` para comparar argumentos.
/// Input: `items` | Output: vetor de `String`.
fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

/// Monta, a partir de `base`, um caso para cada flag incompatível, na ordem documentada.
/// Input: `base` com `home` e/ou `settings` ligados | Output: pares (argumentos, flag esperada).
fn conflict_cases(base: &LaunchArgs) -> Vec<(LaunchArgs, &'static str)> {
    vec![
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
    ]
}

#[test]
fn settings_flag_defaults_to_false() {
    assert!(!LaunchArgs::default().settings);
}

#[test]
fn settings_alone_opens_the_settings_panel() {
    let args = LaunchArgs {
        settings: true,
        ..LaunchArgs::default()
    };
    assert_eq!(
        plan_launch(&args).unwrap(),
        LaunchPlan {
            intent: LaunchIntent::Settings,
            private_override: None,
        }
    );
}

#[test]
fn home_with_settings_opens_the_settings_panel() {
    let args = LaunchArgs {
        home: true,
        settings: true,
        ..LaunchArgs::default()
    };
    assert_eq!(plan_launch(&args).unwrap().intent, LaunchIntent::Settings);
}

#[test]
fn settings_keeps_the_private_override() {
    for home in [false, true] {
        let args = LaunchArgs {
            home,
            settings: true,
            private: true,
            ..LaunchArgs::default()
        };
        assert_eq!(
            plan_launch(&args).unwrap(),
            LaunchPlan {
                intent: LaunchIntent::Settings,
                private_override: Some(true),
            },
            "home = {home}"
        );
    }
}

#[test]
fn home_without_settings_is_unchanged() {
    let args = LaunchArgs {
        home: true,
        ..LaunchArgs::default()
    };
    assert_eq!(plan_launch(&args).unwrap().intent, LaunchIntent::Home);
}

#[test]
fn settings_alone_reports_settings_conflicts_in_the_documented_order() {
    let base = LaunchArgs {
        settings: true,
        ..LaunchArgs::default()
    };
    for (args, flag) in conflict_cases(&base) {
        assert_eq!(
            plan_launch(&args),
            Err(LaunchError::SettingsConflict(flag)),
            "{args:?}"
        );
    }
}

#[test]
fn home_with_settings_still_reports_home_conflicts() {
    let base = LaunchArgs {
        home: true,
        settings: true,
        ..LaunchArgs::default()
    };
    for (args, flag) in conflict_cases(&base) {
        assert_eq!(
            plan_launch(&args),
            Err(LaunchError::HomeConflict(flag)),
            "{args:?}"
        );
    }
}

#[test]
fn settings_conflict_message_names_the_flag() {
    assert_eq!(
        LaunchError::SettingsConflict("--mode").to_string(),
        "--settings cannot be combined with --mode"
    );
    assert_eq!(
        LaunchError::HomeConflict("--mode").to_string(),
        "--home cannot be combined with --mode"
    );
}

#[test]
fn settings_with_an_invalid_delay_is_a_conflict() {
    // Atraso inválido junto de `--settings` é conflito, não `InvalidDelay`.
    let args = LaunchArgs {
        settings: true,
        delay_secs: Some(7),
        ..LaunchArgs::default()
    };
    assert_eq!(
        plan_launch(&args),
        Err(LaunchError::SettingsConflict("--delay"))
    );
}

#[test]
fn settings_command_args_without_private() {
    assert_eq!(
        settings_command_args(false),
        strings(&["--home", "--settings"])
    );
}

#[test]
fn settings_command_args_with_private() {
    assert_eq!(
        settings_command_args(true),
        strings(&["--home", "--settings", "--private"])
    );
}

#[test]
fn settings_command_args_never_carry_capture_flags() {
    for private in [false, true] {
        let args = settings_command_args(private);
        for flag in [
            "--mode",
            "--delay",
            "--timing",
            "--quick",
            "--after",
            "--editor",
            "--history",
        ] {
            assert!(
                !args.iter().any(|a| a == flag),
                "{flag} em {args:?} (private = {private})"
            );
        }
    }
}

#[test]
fn settings_command_args_plan_back_to_settings() {
    // Simula o filho: as flags de `settings_command_args` viram `LaunchArgs` e o plano é Ajustes.
    for private in [false, true] {
        let raw = settings_command_args(private);
        let args = LaunchArgs {
            home: raw.iter().any(|a| a == "--home"),
            settings: raw.iter().any(|a| a == "--settings"),
            private: raw.iter().any(|a| a == "--private"),
            ..LaunchArgs::default()
        };
        assert_eq!(
            plan_launch(&args).unwrap(),
            LaunchPlan {
                intent: LaunchIntent::Settings,
                private_override: if private { Some(true) } else { None },
            }
        );
    }
}
