//! Módulo: `prefs_form_tests`
//! Objetivos: Testes de aceite da tarefa 2B.5: rascunho do formulário de Ajustes (edição campo a
//! campo, limites, cancelar, restaurar padrões, alteração pendente), validação do padrão de nome
//! com prévia e mensagens, e rótulos/opções exibidos pela interface.
//! Principais itens: testes de `SettingsDraft`, `SettingsEdit`, `describe_file_name_error`,
//! `TIMING_CHOICES`, `AFTER_CHOICES`, `THEME_CHOICES`, `FORMAT_CHOICES` e funções `*_label`.
//! Última alteração: 2026-12-21

use std::path::PathBuf;

use lx_snip_core::config::{
    AppConfig, CaptureMode, ImageFormat, ThemePreference, TimingPreference,
    DEFAULT_FILE_NAME_PATTERN,
};
use lx_snip_core::delivery::AfterCapture;
use lx_snip_core::prefs_form::{
    after_label, delay_label, describe_file_name_error, format_label, theme_label, timing_label,
    SettingsDraft, SettingsEdit, AFTER_CHOICES, FORMAT_CHOICES, THEME_CHOICES, TIMING_CHOICES,
};
use lx_snip_core::settings::{FileNameError, Stamp};

/// Instante fixo usado nas prévias de nome.
/// Input: nenhum | Output: `Stamp` de 2026-03-07 14:05:09.
fn sample_stamp() -> Stamp {
    Stamp {
        year: 2026,
        month: 3,
        day: 7,
        hour: 14,
        minute: 5,
        second: 9,
    }
}

#[test]
fn new_draft_is_clean_and_shows_the_saved_values() {
    let saved = AppConfig {
        theme: ThemePreference::Dark,
        overlay_opacity: 50,
        ..AppConfig::default()
    };
    let draft = SettingsDraft::new(saved.clone());
    assert_eq!(draft.current(), &saved);
    assert_eq!(draft.saved(), &saved);
    assert!(!draft.is_dirty());
}

#[test]
fn new_draft_sanitizes_invalid_saved_values_and_is_dirty() {
    let saved = AppConfig {
        default_delay_secs: 7,
        jpeg_quality: 0,
        overlay_opacity: 200,
        ..AppConfig::default()
    };
    let draft = SettingsDraft::new(saved.clone());
    assert_eq!(draft.current(), &saved.clone().sanitized());
    assert_eq!(draft.saved(), &saved);
    assert!(draft.is_dirty());
}

#[test]
fn every_edit_changes_only_its_field() {
    let base = AppConfig::default();
    let cases: Vec<(SettingsEdit, AppConfig)> = vec![
        (
            SettingsEdit::Timing(TimingPreference::Live),
            AppConfig {
                timing: TimingPreference::Live,
                ..base.clone()
            },
        ),
        (
            SettingsEdit::OverlayOpacity(55),
            AppConfig {
                overlay_opacity: 55,
                ..base.clone()
            },
        ),
        (
            SettingsEdit::AfterCapture(Some(AfterCapture::CopyEdit)),
            AppConfig {
                after_capture: Some(AfterCapture::CopyEdit),
                ..base.clone()
            },
        ),
        (
            SettingsEdit::SaveDir(Some(PathBuf::from("/data/caps"))),
            AppConfig {
                save_dir: Some(PathBuf::from("/data/caps")),
                ..base.clone()
            },
        ),
        (
            SettingsEdit::FileNamePattern("Tela {time}".to_string()),
            AppConfig {
                file_name_pattern: "Tela {time}".to_string(),
                ..base.clone()
            },
        ),
        (
            SettingsEdit::ImageFormat(ImageFormat::Jpeg),
            AppConfig {
                image_format: ImageFormat::Jpeg,
                ..base.clone()
            },
        ),
        (
            SettingsEdit::JpegQuality(42),
            AppConfig {
                jpeg_quality: 42,
                ..base.clone()
            },
        ),
        (
            SettingsEdit::Theme(ThemePreference::Light),
            AppConfig {
                theme: ThemePreference::Light,
                ..base.clone()
            },
        ),
        (
            SettingsEdit::PrivateMode(true),
            AppConfig {
                private_mode: true,
                ..base.clone()
            },
        ),
        (
            SettingsEdit::Notify(false),
            AppConfig {
                notify: false,
                ..base.clone()
            },
        ),
    ];
    for (edit, expected) in cases {
        let mut draft = SettingsDraft::new(base.clone());
        draft.apply(edit.clone());
        assert_eq!(draft.current(), &expected, "{edit:?}");
        assert!(draft.is_dirty(), "{edit:?}");
        assert_eq!(draft.saved(), &base, "{edit:?}");
    }
}

#[test]
fn edits_are_clamped_to_their_domain() {
    let mut draft = SettingsDraft::new(AppConfig::default());
    draft.apply(SettingsEdit::OverlayOpacity(250));
    assert_eq!(draft.current().overlay_opacity, 90);
    draft.apply(SettingsEdit::JpegQuality(0));
    assert_eq!(draft.current().jpeg_quality, 1);
    draft.apply(SettingsEdit::JpegQuality(101));
    assert_eq!(draft.current().jpeg_quality, 100);
    draft.apply(SettingsEdit::SaveDir(Some(PathBuf::new())));
    assert_eq!(draft.current().save_dir, None);
    draft.apply(SettingsEdit::SaveDir(Some(PathBuf::from("/x"))));
    draft.apply(SettingsEdit::SaveDir(None));
    assert_eq!(draft.current().save_dir, None);
}

#[test]
fn pattern_edits_are_kept_verbatim_until_validation() {
    let mut draft = SettingsDraft::new(AppConfig::default());
    draft.apply(SettingsEdit::FileNamePattern("  {foo}  ".to_string()));
    assert_eq!(draft.current().file_name_pattern, "  {foo}  ");
}

#[test]
fn reverting_an_edit_makes_the_draft_clean_again() {
    let mut draft = SettingsDraft::new(AppConfig::default());
    draft.apply(SettingsEdit::Notify(false));
    assert!(draft.is_dirty());
    draft.apply(SettingsEdit::Notify(true));
    assert!(!draft.is_dirty());
}

#[test]
fn edits_keep_fields_that_are_not_on_the_form() {
    let saved = AppConfig {
        default_mode: CaptureMode::Window,
        history_max_items: 7,
        save_original_to_history: true,
        ..AppConfig::default()
    };
    let mut draft = SettingsDraft::new(saved.clone());
    draft.apply(SettingsEdit::Theme(ThemePreference::Dark));
    let current = draft.current();
    assert_eq!(current.default_mode, CaptureMode::Window);
    assert_eq!(current.history_max_items, 7);
    assert!(current.save_original_to_history);
}

#[test]
fn cancel_discards_edits() {
    let saved = AppConfig {
        theme: ThemePreference::Dark,
        ..AppConfig::default()
    };
    let mut draft = SettingsDraft::new(saved.clone());
    draft.apply(SettingsEdit::Theme(ThemePreference::Light));
    draft.apply(SettingsEdit::PrivateMode(true));
    draft.cancel();
    assert_eq!(draft.current(), &saved);
    assert!(!draft.is_dirty());
}

#[test]
fn restore_defaults_resets_every_field_but_does_not_save() {
    let saved = AppConfig {
        default_mode: CaptureMode::Freeform,
        history_max_items: 3,
        theme: ThemePreference::Dark,
        save_dir: Some(PathBuf::from("/x")),
        ..AppConfig::default()
    };
    let mut draft = SettingsDraft::new(saved.clone());
    draft.restore_defaults();
    assert_eq!(draft.current(), &AppConfig::default());
    assert_eq!(draft.saved(), &saved);
    assert!(draft.is_dirty());
    let mut clean = SettingsDraft::new(AppConfig::default());
    clean.restore_defaults();
    assert!(!clean.is_dirty());
}

#[test]
fn validate_returns_the_sanitized_config_to_save() {
    let mut draft = SettingsDraft::new(AppConfig::default());
    draft.apply(SettingsEdit::FileNamePattern("Tela {date}".to_string()));
    draft.apply(SettingsEdit::ImageFormat(ImageFormat::Jpeg));
    let to_save = draft.validate(&sample_stamp()).unwrap();
    assert_eq!(
        to_save,
        AppConfig {
            file_name_pattern: "Tela {date}".to_string(),
            image_format: ImageFormat::Jpeg,
            ..AppConfig::default()
        }
    );
    // Validar não salva nem limpa o rascunho.
    assert!(draft.is_dirty());
}

#[test]
fn validate_blocks_unknown_tokens_and_empty_names() {
    let mut draft = SettingsDraft::new(AppConfig::default());
    draft.apply(SettingsEdit::FileNamePattern("Snip {foo}".to_string()));
    assert_eq!(
        draft.validate(&sample_stamp()),
        Err(FileNameError::UnknownToken("foo".to_string()))
    );
    draft.apply(SettingsEdit::FileNamePattern("   ".to_string()));
    assert_eq!(draft.validate(&sample_stamp()), Err(FileNameError::Empty));
    draft.apply(SettingsEdit::FileNamePattern(String::new()));
    assert_eq!(draft.validate(&sample_stamp()), Err(FileNameError::Empty));
    draft.apply(SettingsEdit::FileNamePattern(" . ".to_string()));
    assert_eq!(draft.validate(&sample_stamp()), Err(FileNameError::Empty));
}

#[test]
fn preview_shows_the_full_file_name_with_extension() {
    let mut draft = SettingsDraft::new(AppConfig::default());
    assert_eq!(
        draft.file_name_preview(&sample_stamp()),
        Ok("Snip_2026-03-07_14-05-09.png".to_string())
    );
    draft.apply(SettingsEdit::ImageFormat(ImageFormat::Jpeg));
    draft.apply(SettingsEdit::FileNamePattern("a/b {hour}h".to_string()));
    assert_eq!(
        draft.file_name_preview(&sample_stamp()),
        Ok("a_b 14h.jpg".to_string())
    );
    draft.apply(SettingsEdit::FileNamePattern("{x}".to_string()));
    assert_eq!(
        draft.file_name_preview(&sample_stamp()),
        Err(FileNameError::UnknownToken("x".to_string()))
    );
}

#[test]
fn mark_saved_makes_the_saved_config_the_new_baseline() {
    let mut draft = SettingsDraft::new(AppConfig::default());
    draft.apply(SettingsEdit::PrivateMode(true));
    let to_save = draft.validate(&sample_stamp()).unwrap();
    draft.mark_saved(to_save.clone());
    assert_eq!(draft.saved(), &to_save);
    assert_eq!(draft.current(), &to_save);
    assert!(!draft.is_dirty());
    draft.cancel();
    assert_eq!(draft.current(), &to_save);
}

#[test]
fn file_name_error_messages_are_in_portuguese() {
    assert_eq!(
        describe_file_name_error(&FileNameError::UnknownToken("foo".to_string())),
        "Marcador desconhecido: {foo}. Use {date}, {time}, {year}, {month}, {day}, {hour}, \
         {minute} ou {second}."
    );
    assert_eq!(
        describe_file_name_error(&FileNameError::Empty),
        "O nome do arquivo ficou vazio."
    );
}

#[test]
fn default_pattern_is_valid_for_the_form() {
    let mut draft = SettingsDraft::new(AppConfig::default());
    draft.apply(SettingsEdit::FileNamePattern(
        DEFAULT_FILE_NAME_PATTERN.to_string(),
    ));
    assert!(draft.validate(&sample_stamp()).is_ok());
}

#[test]
fn choices_are_listed_in_display_order() {
    assert_eq!(
        TIMING_CHOICES,
        [
            TimingPreference::Auto,
            TimingPreference::Frozen,
            TimingPreference::Live
        ]
    );
    assert_eq!(
        AFTER_CHOICES,
        [
            None,
            Some(AfterCapture::Edit),
            Some(AfterCapture::Copy),
            Some(AfterCapture::CopyEdit)
        ]
    );
    assert_eq!(
        THEME_CHOICES,
        [
            ThemePreference::System,
            ThemePreference::Light,
            ThemePreference::Dark
        ]
    );
    assert_eq!(FORMAT_CHOICES, [ImageFormat::Png, ImageFormat::Jpeg]);
}

#[test]
fn labels_are_in_portuguese() {
    assert_eq!(timing_label(TimingPreference::Auto), "Automático");
    assert_eq!(timing_label(TimingPreference::Frozen), "Congelar a tela");
    assert_eq!(
        timing_label(TimingPreference::Live),
        "Ao vivo (experimental)"
    );
    assert_eq!(after_label(None), "Padrão do ponto de entrada");
    assert_eq!(after_label(Some(AfterCapture::Edit)), "Abrir no editor");
    assert_eq!(after_label(Some(AfterCapture::Copy)), "Copiar");
    assert_eq!(
        after_label(Some(AfterCapture::CopyEdit)),
        "Copiar e abrir no editor"
    );
    assert_eq!(theme_label(ThemePreference::System), "Seguir o sistema");
    assert_eq!(theme_label(ThemePreference::Light), "Claro");
    assert_eq!(theme_label(ThemePreference::Dark), "Escuro");
    assert_eq!(format_label(ImageFormat::Png), "PNG");
    assert_eq!(format_label(ImageFormat::Jpeg), "JPEG");
    assert_eq!(delay_label(0), "Sem atraso");
    assert_eq!(delay_label(3), "3 segundos");
    assert_eq!(delay_label(5), "5 segundos");
    assert_eq!(delay_label(10), "10 segundos");
}
