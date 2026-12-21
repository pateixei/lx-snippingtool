//! Módulo: `launch_open_tests`
//! Objetivos: Testes de aceite da tarefa 2D.4: um arquivo posicional (o `%f` do `.desktop`, usado
//! por "Abrir com") vira `LaunchIntent::Editor`, aceita `--home` e `--private`, recusa as flags
//! incompatíveis na ordem documentada com `LaunchError::OpenConflict`, e `editor_command_args`
//! monta os argumentos do processo filho que abre outro arquivo no editor.
//! Principais itens: testes de `LaunchArgs::open_file`, `LaunchError::OpenConflict`,
//! `plan_launch` e `editor_command_args`.
//! Última alteração: 2026-12-21

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use lx_snip_core::config::{CaptureMode, TimingPreference};
use lx_snip_core::delivery::AfterCapture;
use lx_snip_core::launch::{
    editor_command_args, plan_launch, LaunchArgs, LaunchError, LaunchIntent,
};

/// Argumentos só com o arquivo posicional.
/// Input: nenhum | Output: `LaunchArgs` com `open_file = Some("/img/a.png")`.
fn with_file() -> LaunchArgs {
    LaunchArgs {
        open_file: Some(PathBuf::from("/img/a.png")),
        ..LaunchArgs::default()
    }
}

#[test]
fn default_has_no_file() {
    assert_eq!(LaunchArgs::default().open_file, None);
}

#[test]
fn file_alone_opens_the_editor() {
    let plan = plan_launch(&with_file()).unwrap();
    assert_eq!(
        plan.intent,
        LaunchIntent::Editor(PathBuf::from("/img/a.png"))
    );
    assert_eq!(plan.private_override, None);
}

#[test]
fn desktop_exec_with_home_and_file_opens_the_editor() {
    // `Exec=lx-snippingtool --home %f` com um arquivo.
    let args = LaunchArgs {
        home: true,
        ..with_file()
    };
    assert_eq!(
        plan_launch(&args).unwrap().intent,
        LaunchIntent::Editor(PathBuf::from("/img/a.png"))
    );
    // Sem arquivo, `--home` continua abrindo a tela inicial.
    let home = LaunchArgs {
        home: true,
        ..LaunchArgs::default()
    };
    assert_eq!(plan_launch(&home).unwrap().intent, LaunchIntent::Home);
}

#[test]
fn private_is_kept() {
    let args = LaunchArgs {
        private: true,
        home: true,
        ..with_file()
    };
    let plan = plan_launch(&args).unwrap();
    assert_eq!(plan.private_override, Some(true));
    assert!(matches!(plan.intent, LaunchIntent::Editor(_)));
}

#[test]
fn conflicts_follow_the_documented_order() {
    let all = LaunchArgs {
        editor: Some(PathBuf::from("b.png")),
        settings: true,
        history: true,
        mode: Some(CaptureMode::Rect),
        quick: true,
        after: Some(AfterCapture::Copy),
        timing: Some(TimingPreference::Live),
        delay_secs: Some(3),
        ..with_file()
    };
    let mut args = all;
    let expected = [
        "--editor",
        "--settings",
        "--history",
        "--mode",
        "--quick",
        "--after",
        "--timing",
        "--delay",
    ];
    for flag in expected {
        assert_eq!(plan_launch(&args), Err(LaunchError::OpenConflict(flag)));
        match flag {
            "--editor" => args.editor = None,
            "--settings" => args.settings = false,
            "--history" => args.history = false,
            "--mode" => args.mode = None,
            "--quick" => args.quick = false,
            "--after" => args.after = None,
            "--timing" => args.timing = None,
            _ => args.delay_secs = None,
        }
    }
    assert!(plan_launch(&args).is_ok());
}

#[test]
fn invalid_delay_with_a_file_is_a_conflict() {
    let args = LaunchArgs {
        delay_secs: Some(7),
        ..with_file()
    };
    assert_eq!(
        plan_launch(&args),
        Err(LaunchError::OpenConflict("--delay"))
    );
}

#[test]
fn conflict_message() {
    assert_eq!(
        LaunchError::OpenConflict("--mode").to_string(),
        "a file to open cannot be combined with --mode"
    );
}

#[test]
fn editor_flag_without_file_is_unchanged() {
    let args = LaunchArgs {
        editor: Some(PathBuf::from("c.png")),
        ..LaunchArgs::default()
    };
    assert_eq!(
        plan_launch(&args).unwrap().intent,
        LaunchIntent::Editor(PathBuf::from("c.png"))
    );
}

#[test]
fn editor_child_arguments() {
    assert_eq!(
        editor_command_args(Path::new("/img/x y.png"), false),
        vec![OsString::from("--editor"), OsString::from("/img/x y.png")]
    );
    assert_eq!(
        editor_command_args(Path::new("rel.jpg"), true),
        vec![
            OsString::from("--editor"),
            OsString::from("rel.jpg"),
            OsString::from("--private")
        ]
    );
}

#[cfg(unix)]
#[test]
fn editor_child_arguments_keep_non_utf8_names() {
    use std::os::unix::ffi::OsStrExt;
    let raw = std::ffi::OsStr::from_bytes(b"/img/\xff.png");
    let args = editor_command_args(Path::new(raw), false);
    assert_eq!(args[1].as_os_str(), raw);
}
