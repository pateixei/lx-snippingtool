//! Módulo: `settings_tests`
//! Objetivos: Testes de aceite das preferências da Fase 2 (incremento 2a): novos campos de
//! `AppConfig`, migração, persistência, `sanitized`, precedência de lançamento, nome de arquivo
//! e caminho único.
//! Principais itens: testes de `AppConfig`, `resolve_launch`, `render_file_name`,
//! `file_name_with_extension` e `unique_path`.
//! Última alteração: 2026-12-21

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use lx_snip_core::capture::CaptureTiming;
use lx_snip_core::config::{
    is_valid_delay, load_or_default_from, save_atomic_to, AppConfig, CaptureMode, ConfigError,
    ImageFormat, ThemePreference, TimingPreference, DEFAULT_FILE_NAME_PATTERN,
    DEFAULT_HISTORY_MAX_ITEMS, VALID_DELAY_SECS,
};
use lx_snip_core::delivery::{AfterCapture, EntryPoint};
use lx_snip_core::export::ExportFormat;
use lx_snip_core::i18n::LanguagePreference;
use lx_snip_core::settings::{
    file_name_with_extension, render_file_name, resolve_launch, unique_path, EntryDefaults,
    FileNameError, LaunchOverrides, LaunchSettings, Stamp, MAX_FILE_NAME_CHARS,
};

/// Gera um caminho temporário exclusivo para este processo.
/// Input: `name` | Output: caminho em `temp_dir`.
fn temp_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("lx_snip_settings_{}_{name}", std::process::id()))
}

/// Grava `contents` em um arquivo temporário, carrega a configuração e apaga o arquivo.
/// Input: `name` do arquivo e `contents` TOML | Output: resultado de `load_or_default_from`.
fn load_from_text(name: &str, contents: &str) -> Result<AppConfig, ConfigError> {
    let path = temp_path(name);
    std::fs::write(&path, contents).unwrap();
    let loaded = load_or_default_from(&path);
    let _ = std::fs::remove_file(&path);
    loaded
}

/// Salva `config` em um arquivo temporário e devolve o texto gravado e a configuração relida.
/// Input: `name` do arquivo e `config` | Output: `(texto TOML, AppConfig relida)`.
fn save_and_reload(name: &str, config: &AppConfig) -> (String, AppConfig) {
    let path = temp_path(name);
    save_atomic_to(config, &path).unwrap();
    let written = std::fs::read_to_string(&path).unwrap();
    let loaded = load_or_default_from(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    (written, loaded)
}

/// Carimbo fixo usado nos testes de nome: 2026-03-07 09:05:02.
/// Input: nenhum | Output: `Stamp`.
fn stamp() -> Stamp {
    Stamp {
        year: 2026,
        month: 3,
        day: 7,
        hour: 9,
        minute: 5,
        second: 2,
    }
}

/// Atalho para renderizar um padrão com o carimbo fixo.
/// Input: `pattern` | Output: resultado de `render_file_name`.
fn render(pattern: &str) -> Result<String, FileNameError> {
    render_file_name(pattern, &stamp())
}

/// Resolve um caminho único em `/caps` considerando `taken` como nomes já existentes.
/// Input: `taken` (nomes de arquivo em `/caps`) e `file_name` | Output: caminho escolhido.
fn unique_in_caps(taken: &[&str], file_name: &str) -> PathBuf {
    let dir = Path::new("/caps");
    let existing: HashSet<PathBuf> = taken.iter().map(|name| dir.join(name)).collect();
    unique_path(dir, file_name, |p| existing.contains(p))
}

// ---------------------------------------------------------------------------
// Padrões e conversões
// ---------------------------------------------------------------------------

#[test]
fn defaults_of_the_new_fields() {
    let c = AppConfig::default();
    assert_eq!(c.save_dir, None);
    assert_eq!(c.file_name_pattern, "Snip_{date}_{time}");
    assert_eq!(DEFAULT_FILE_NAME_PATTERN, "Snip_{date}_{time}");
    assert_eq!(c.image_format, ImageFormat::Png);
    assert_eq!(c.jpeg_quality, 90);
    assert_eq!(c.theme, ThemePreference::System);
    assert!(!c.private_mode);
    assert_eq!(c.timing, TimingPreference::Auto);
}

#[test]
fn defaults_of_the_existing_fields_do_not_change() {
    let c = AppConfig::default();
    assert_eq!(c.default_mode, CaptureMode::Rect);
    assert_eq!(c.default_delay_secs, 0);
    assert!(!c.auto_copy);
    assert!(!c.save_original_to_history);
    assert_eq!(c.history_max_items, DEFAULT_HISTORY_MAX_ITEMS);
    assert_eq!(c.after_capture, None);
    assert!(c.notify);
}

#[test]
fn enum_defaults() {
    assert_eq!(ImageFormat::default(), ImageFormat::Png);
    assert_eq!(ThemePreference::default(), ThemePreference::System);
    assert_eq!(TimingPreference::default(), TimingPreference::Auto);
}

#[test]
fn valid_delays() {
    assert_eq!(VALID_DELAY_SECS, [0, 3, 5, 10]);
    for d in [0u8, 3, 5, 10] {
        assert!(is_valid_delay(d), "{d} deveria ser válido");
    }
    for d in [1u8, 2, 4, 6, 7, 9, 11, 30, 255] {
        assert!(!is_valid_delay(d), "{d} deveria ser inválido");
    }
}

#[test]
fn image_format_extension() {
    assert_eq!(ImageFormat::Png.extension(), "png");
    assert_eq!(ImageFormat::Jpeg.extension(), "jpg");
}

#[test]
fn image_format_to_export_format() {
    assert_eq!(ImageFormat::Png.to_export(90), ExportFormat::Png);
    assert_eq!(ImageFormat::Png.to_export(0), ExportFormat::Png);
    assert_eq!(
        ImageFormat::Jpeg.to_export(75),
        ExportFormat::Jpeg { quality: 75 }
    );
    assert_eq!(
        ImageFormat::Jpeg.to_export(0),
        ExportFormat::Jpeg { quality: 1 }
    );
    assert_eq!(
        ImageFormat::Jpeg.to_export(101),
        ExportFormat::Jpeg { quality: 100 }
    );
    assert_eq!(
        ImageFormat::Jpeg.to_export(255),
        ExportFormat::Jpeg { quality: 100 }
    );
}

#[test]
fn app_config_export_format() {
    assert_eq!(AppConfig::default().export_format(), ExportFormat::Png);
    let jpeg = AppConfig {
        image_format: ImageFormat::Jpeg,
        jpeg_quality: 60,
        ..AppConfig::default()
    };
    assert_eq!(jpeg.export_format(), ExportFormat::Jpeg { quality: 60 });
    let out_of_range = AppConfig {
        image_format: ImageFormat::Jpeg,
        jpeg_quality: 0,
        ..AppConfig::default()
    };
    assert_eq!(
        out_of_range.export_format(),
        ExportFormat::Jpeg { quality: 1 }
    );
}

#[test]
fn timing_preference_to_capture_timing() {
    assert_eq!(
        CaptureTiming::from(TimingPreference::Auto),
        CaptureTiming::Auto
    );
    assert_eq!(
        CaptureTiming::from(TimingPreference::Frozen),
        CaptureTiming::Frozen
    );
    assert_eq!(
        CaptureTiming::from(TimingPreference::Live),
        CaptureTiming::Live
    );
}

// ---------------------------------------------------------------------------
// Persistência
// ---------------------------------------------------------------------------

#[test]
fn legacy_file_keeps_old_values_and_gets_new_defaults() {
    let legacy = "default_mode = \"window\"\n\
                  default_delay_secs = 5\n\
                  auto_copy = true\n\
                  save_original_to_history = true\n\
                  history_max_items = 30\n\
                  after_capture = \"copy\"\n\
                  notify = false\n";
    let loaded = load_from_text("legacy.toml", legacy).unwrap();
    let expected = AppConfig {
        default_mode: CaptureMode::Window,
        default_delay_secs: 5,
        auto_copy: true,
        save_original_to_history: true,
        history_max_items: 30,
        after_capture: Some(AfterCapture::Copy),
        notify: false,
        ..AppConfig::default()
    };
    assert_eq!(loaded, expected);
}

#[test]
fn empty_file_is_the_default() {
    assert_eq!(
        load_from_text("empty.toml", "").unwrap(),
        AppConfig::default()
    );
}

#[test]
fn missing_file_is_the_default() {
    let path = temp_path("does-not-exist.toml");
    let _ = std::fs::remove_file(&path);
    assert_eq!(load_or_default_from(&path).unwrap(), AppConfig::default());
}

#[test]
fn round_trip_with_every_new_field_changed() {
    let config = AppConfig {
        save_dir: Some(PathBuf::from("/tmp/capturas")),
        file_name_pattern: "Captura {date}".to_string(),
        image_format: ImageFormat::Jpeg,
        jpeg_quality: 75,
        theme: ThemePreference::Dark,
        private_mode: true,
        timing: TimingPreference::Frozen,
        ..AppConfig::default()
    };
    let (written, loaded) = save_and_reload("round-trip.toml", &config);
    assert_eq!(loaded, config);
    assert!(
        written.contains("save_dir = \"/tmp/capturas\""),
        "{written}"
    );
    assert!(
        written.contains("file_name_pattern = \"Captura {date}\""),
        "{written}"
    );
    assert!(written.contains("image_format = \"jpeg\""), "{written}");
    assert!(written.contains("jpeg_quality = 75"), "{written}");
    assert!(written.contains("theme = \"dark\""), "{written}");
    assert!(written.contains("private_mode = true"), "{written}");
    assert!(written.contains("timing = \"frozen\""), "{written}");
}

#[test]
fn saving_the_default_omits_save_dir_and_writes_the_rest() {
    let (written, loaded) = save_and_reload("defaults.toml", &AppConfig::default());
    assert_eq!(loaded, AppConfig::default());
    assert!(!written.contains("save_dir"), "{written}");
    assert!(
        written.contains("file_name_pattern = \"Snip_{date}_{time}\""),
        "{written}"
    );
    assert!(written.contains("image_format = \"png\""), "{written}");
    assert!(written.contains("jpeg_quality = 90"), "{written}");
    assert!(written.contains("theme = \"system\""), "{written}");
    assert!(written.contains("private_mode = false"), "{written}");
    assert!(written.contains("timing = \"auto\""), "{written}");
}

#[test]
fn enum_values_are_read_in_kebab_case() {
    let text = "image_format = \"jpeg\"\ntheme = \"light\"\ntiming = \"live\"\n";
    let c = load_from_text("kebab.toml", text).unwrap();
    assert_eq!(c.image_format, ImageFormat::Jpeg);
    assert_eq!(c.theme, ThemePreference::Light);
    assert_eq!(c.timing, TimingPreference::Live);
    // Os demais campos continuam nos padrões.
    assert_eq!(
        c,
        AppConfig {
            image_format: ImageFormat::Jpeg,
            theme: ThemePreference::Light,
            timing: TimingPreference::Live,
            ..AppConfig::default()
        }
    );
}

#[test]
fn unknown_enum_value_is_a_parse_error() {
    assert!(matches!(
        load_from_text("bad-theme.toml", "theme = \"blue\"\n"),
        Err(ConfigError::Parse(_))
    ));
    assert!(matches!(
        load_from_text("bad-format.toml", "image_format = \"gif\"\n"),
        Err(ConfigError::Parse(_))
    ));
    assert!(matches!(
        load_from_text("bad-timing.toml", "timing = \"Frozen\"\n"),
        Err(ConfigError::Parse(_))
    ));
}

#[test]
fn restoring_defaults_overwrites_a_customised_file() {
    let path = temp_path("restore.toml");
    let custom = AppConfig {
        save_dir: Some(PathBuf::from("/tmp/x")),
        theme: ThemePreference::Dark,
        private_mode: true,
        default_delay_secs: 10,
        ..AppConfig::default()
    };
    save_atomic_to(&custom, &path).unwrap();
    save_atomic_to(&AppConfig::default(), &path).unwrap();
    let written = std::fs::read_to_string(&path).unwrap();
    let loaded = load_or_default_from(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    assert_eq!(loaded, AppConfig::default());
    assert!(!written.contains("save_dir"), "{written}");
}

// ---------------------------------------------------------------------------
// sanitized
// ---------------------------------------------------------------------------

#[test]
fn sanitized_keeps_a_valid_config_untouched() {
    let config = AppConfig {
        default_mode: CaptureMode::Freeform,
        default_delay_secs: 3,
        auto_copy: true,
        save_original_to_history: true,
        history_max_items: 7,
        after_capture: Some(AfterCapture::Edit),
        notify: false,
        save_dir: Some(PathBuf::from("/home/u/Imagens")),
        file_name_pattern: " meu {date} ".to_string(),
        image_format: ImageFormat::Jpeg,
        jpeg_quality: 1,
        theme: ThemePreference::Light,
        private_mode: true,
        timing: TimingPreference::Live,
        // Campo da tarefa 2B.1; 38 está dentro do domínio (0..=90).
        overlay_opacity: 38,
        // Campo da tarefa 2D.2.
        language: LanguagePreference::En,
    };
    assert_eq!(config.clone().sanitized(), config);
    assert_eq!(AppConfig::default().sanitized(), AppConfig::default());
}

#[test]
fn sanitized_resets_invalid_delays_to_zero() {
    for d in [0u8, 3, 5, 10] {
        let c = AppConfig {
            default_delay_secs: d,
            ..AppConfig::default()
        };
        assert_eq!(c.sanitized().default_delay_secs, d);
    }
    for d in [1u8, 2, 4, 7, 11, 255] {
        let c = AppConfig {
            default_delay_secs: d,
            ..AppConfig::default()
        };
        assert_eq!(c.sanitized().default_delay_secs, 0, "atraso {d}");
    }
}

#[test]
fn sanitized_clamps_jpeg_quality() {
    for (input, expected) in [
        (0u8, 1u8),
        (1, 1),
        (50, 50),
        (100, 100),
        (101, 100),
        (255, 100),
    ] {
        let c = AppConfig {
            jpeg_quality: input,
            ..AppConfig::default()
        };
        assert_eq!(c.sanitized().jpeg_quality, expected, "qualidade {input}");
    }
}

#[test]
fn sanitized_restores_a_blank_pattern() {
    for blank in ["", " ", "   \t  ", "\n"] {
        let c = AppConfig {
            file_name_pattern: blank.to_string(),
            ..AppConfig::default()
        };
        assert_eq!(c.sanitized().file_name_pattern, DEFAULT_FILE_NAME_PATTERN);
    }
    // Padrão não vazio é mantido como está (sem aparar), mesmo com token desconhecido.
    for kept in [" x ", "{foo}", "Tela"] {
        let c = AppConfig {
            file_name_pattern: kept.to_string(),
            ..AppConfig::default()
        };
        assert_eq!(c.sanitized().file_name_pattern, kept);
    }
}

#[test]
fn sanitized_turns_an_empty_save_dir_into_none() {
    let empty = AppConfig {
        save_dir: Some(PathBuf::new()),
        ..AppConfig::default()
    };
    assert_eq!(empty.sanitized().save_dir, None);
    let set = AppConfig {
        save_dir: Some(PathBuf::from("relativo/pasta")),
        ..AppConfig::default()
    };
    assert_eq!(
        set.sanitized().save_dir,
        Some(PathBuf::from("relativo/pasta"))
    );
}

#[test]
fn sanitized_keeps_history_max_items_including_zero() {
    for n in [0usize, 1, 30, 50, 10_000] {
        let c = AppConfig {
            history_max_items: n,
            ..AppConfig::default()
        };
        assert_eq!(c.sanitized().history_max_items, n);
    }
}

#[test]
fn sanitized_is_idempotent() {
    let messy = AppConfig {
        default_delay_secs: 7,
        jpeg_quality: 0,
        file_name_pattern: "  ".to_string(),
        save_dir: Some(PathBuf::new()),
        ..AppConfig::default()
    };
    let once = messy.sanitized();
    assert_eq!(once.clone().sanitized(), once);
    assert_eq!(
        once,
        AppConfig {
            jpeg_quality: 1,
            ..AppConfig::default()
        }
    );
}

// ---------------------------------------------------------------------------
// Precedência: CLI > ponto de entrada > preferências > padrão
// ---------------------------------------------------------------------------

#[test]
fn nothing_set_gives_the_defaults() {
    let s = resolve_launch(
        &LaunchOverrides::default(),
        &EntryDefaults::default(),
        &AppConfig::default(),
    );
    assert_eq!(
        s,
        LaunchSettings {
            origin: EntryPoint::Window,
            mode: CaptureMode::Rect,
            delay_secs: 0,
            timing: TimingPreference::Auto,
            after: None,
            private: false,
        }
    );
}

#[test]
fn preferences_apply_when_nothing_overrides_them() {
    let prefs = AppConfig {
        default_mode: CaptureMode::Window,
        default_delay_secs: 5,
        timing: TimingPreference::Frozen,
        after_capture: Some(AfterCapture::Copy),
        private_mode: true,
        ..AppConfig::default()
    };
    let s = resolve_launch(
        &LaunchOverrides::default(),
        &EntryDefaults::default(),
        &prefs,
    );
    assert_eq!(
        s,
        LaunchSettings {
            origin: EntryPoint::Window,
            mode: CaptureMode::Window,
            delay_secs: 5,
            timing: TimingPreference::Frozen,
            after: Some(AfterCapture::Copy),
            private: true,
        }
    );
}

#[test]
fn entry_point_beats_preferences() {
    let prefs = AppConfig {
        default_mode: CaptureMode::Window,
        default_delay_secs: 5,
        timing: TimingPreference::Frozen,
        after_capture: Some(AfterCapture::Copy),
        ..AppConfig::default()
    };
    let entry = EntryDefaults {
        origin: EntryPoint::Window,
        mode: Some(CaptureMode::Record),
        delay_secs: Some(3),
        timing: Some(TimingPreference::Live),
        after: Some(AfterCapture::Edit),
    };
    let s = resolve_launch(&LaunchOverrides::default(), &entry, &prefs);
    assert_eq!(s.mode, CaptureMode::Record);
    assert_eq!(s.delay_secs, 3);
    assert_eq!(s.timing, TimingPreference::Live);
    assert_eq!(s.after, Some(AfterCapture::Edit));
}

#[test]
fn cli_beats_entry_point_and_preferences() {
    let prefs = AppConfig {
        default_mode: CaptureMode::Window,
        default_delay_secs: 5,
        timing: TimingPreference::Frozen,
        after_capture: Some(AfterCapture::Copy),
        private_mode: true,
        ..AppConfig::default()
    };
    let entry = EntryDefaults {
        origin: EntryPoint::Window,
        mode: Some(CaptureMode::Record),
        delay_secs: Some(3),
        timing: Some(TimingPreference::Live),
        after: Some(AfterCapture::Edit),
    };
    let cli = LaunchOverrides {
        mode: Some(CaptureMode::Fullscreen),
        delay_secs: Some(10),
        timing: Some(TimingPreference::Auto),
        after: Some(AfterCapture::CopyEdit),
        private: Some(false),
    };
    let s = resolve_launch(&cli, &entry, &prefs);
    assert_eq!(
        s,
        LaunchSettings {
            origin: EntryPoint::Window,
            mode: CaptureMode::Fullscreen,
            delay_secs: 10,
            timing: TimingPreference::Auto,
            after: Some(AfterCapture::CopyEdit),
            private: false,
        }
    );
}

#[test]
fn explicit_zero_delay_on_the_cli_is_honoured() {
    let prefs = AppConfig {
        default_delay_secs: 5,
        ..AppConfig::default()
    };
    let entry = EntryDefaults {
        delay_secs: Some(3),
        ..EntryDefaults::default()
    };
    let cli = LaunchOverrides {
        delay_secs: Some(0),
        ..LaunchOverrides::default()
    };
    assert_eq!(resolve_launch(&cli, &entry, &prefs).delay_secs, 0);
}

#[test]
fn invalid_cli_delay_falls_back_to_the_entry_point() {
    let prefs = AppConfig {
        default_delay_secs: 5,
        ..AppConfig::default()
    };
    let entry = EntryDefaults {
        delay_secs: Some(3),
        ..EntryDefaults::default()
    };
    let cli = LaunchOverrides {
        delay_secs: Some(7),
        ..LaunchOverrides::default()
    };
    assert_eq!(resolve_launch(&cli, &entry, &prefs).delay_secs, 3);
}

#[test]
fn invalid_cli_and_entry_delays_fall_back_to_preferences() {
    let prefs = AppConfig {
        default_delay_secs: 5,
        ..AppConfig::default()
    };
    let entry = EntryDefaults {
        delay_secs: Some(4),
        ..EntryDefaults::default()
    };
    let cli = LaunchOverrides {
        delay_secs: Some(7),
        ..LaunchOverrides::default()
    };
    assert_eq!(resolve_launch(&cli, &entry, &prefs).delay_secs, 5);
}

#[test]
fn invalid_delays_everywhere_fall_back_to_zero() {
    let prefs = AppConfig {
        default_delay_secs: 8,
        ..AppConfig::default()
    };
    let entry = EntryDefaults {
        delay_secs: Some(4),
        ..EntryDefaults::default()
    };
    let cli = LaunchOverrides {
        delay_secs: Some(255),
        ..LaunchOverrides::default()
    };
    assert_eq!(resolve_launch(&cli, &entry, &prefs).delay_secs, 0);
    assert_eq!(
        resolve_launch(
            &LaunchOverrides::default(),
            &EntryDefaults::default(),
            &prefs
        )
        .delay_secs,
        0
    );
}

#[test]
fn quick_entry_ignores_the_saved_destination() {
    let prefs = AppConfig {
        after_capture: Some(AfterCapture::Edit),
        ..AppConfig::default()
    };
    let quick = EntryDefaults {
        origin: EntryPoint::Quick,
        ..EntryDefaults::default()
    };
    let s = resolve_launch(&LaunchOverrides::default(), &quick, &prefs);
    assert_eq!(s.origin, EntryPoint::Quick);
    assert_eq!(s.after, None);

    let quick_with_after = EntryDefaults {
        after: Some(AfterCapture::Copy),
        ..quick
    };
    let s = resolve_launch(&LaunchOverrides::default(), &quick_with_after, &prefs);
    assert_eq!(s.after, Some(AfterCapture::Copy));

    let cli = LaunchOverrides {
        after: Some(AfterCapture::CopyEdit),
        ..LaunchOverrides::default()
    };
    let s = resolve_launch(&cli, &quick, &prefs);
    assert_eq!(s.after, Some(AfterCapture::CopyEdit));
}

#[test]
fn quick_entry_still_uses_the_other_preferences() {
    let prefs = AppConfig {
        default_mode: CaptureMode::Freeform,
        default_delay_secs: 10,
        timing: TimingPreference::Live,
        private_mode: true,
        ..AppConfig::default()
    };
    let quick = EntryDefaults {
        origin: EntryPoint::Quick,
        ..EntryDefaults::default()
    };
    let s = resolve_launch(&LaunchOverrides::default(), &quick, &prefs);
    assert_eq!(
        s,
        LaunchSettings {
            origin: EntryPoint::Quick,
            mode: CaptureMode::Freeform,
            delay_secs: 10,
            timing: TimingPreference::Live,
            after: None,
            private: true,
        }
    );
}

#[test]
fn private_mode_precedence() {
    let on = AppConfig {
        private_mode: true,
        ..AppConfig::default()
    };
    let entry = EntryDefaults::default();
    let none = LaunchOverrides::default();
    let force_off = LaunchOverrides {
        private: Some(false),
        ..LaunchOverrides::default()
    };
    let force_on = LaunchOverrides {
        private: Some(true),
        ..LaunchOverrides::default()
    };
    assert!(resolve_launch(&none, &entry, &on).private);
    assert!(!resolve_launch(&force_off, &entry, &on).private);
    assert!(resolve_launch(&force_on, &entry, &AppConfig::default()).private);
    assert!(!resolve_launch(&none, &entry, &AppConfig::default()).private);
}

// ---------------------------------------------------------------------------
// Nome de arquivo
// ---------------------------------------------------------------------------

#[test]
fn each_token_is_expanded_with_zero_padding() {
    assert_eq!(render("{date}").unwrap(), "2026-03-07");
    assert_eq!(render("{time}").unwrap(), "09-05-02");
    assert_eq!(render("{year}").unwrap(), "2026");
    assert_eq!(render("{month}").unwrap(), "03");
    assert_eq!(render("{day}").unwrap(), "07");
    assert_eq!(render("{hour}").unwrap(), "09");
    assert_eq!(render("{minute}").unwrap(), "05");
    assert_eq!(render("{second}").unwrap(), "02");
}

#[test]
fn default_pattern_and_mixed_text() {
    assert_eq!(
        render(DEFAULT_FILE_NAME_PATTERN).unwrap(),
        "Snip_2026-03-07_09-05-02"
    );
    assert_eq!(
        render("{year}{month}{day}-{hour}{minute}{second} tela").unwrap(),
        "20260307-090502 tela"
    );
    assert_eq!(render("{day}{day}").unwrap(), "0707");
    assert_eq!(render("sem tokens").unwrap(), "sem tokens");
}

#[test]
fn year_is_padded_to_four_digits_and_two_digit_fields_keep_their_value() {
    let s = Stamp {
        year: 987,
        month: 12,
        day: 31,
        hour: 23,
        minute: 59,
        second: 58,
    };
    assert_eq!(
        render_file_name("{date} {time}", &s).unwrap(),
        "0987-12-31 23-59-58"
    );
}

#[test]
fn unknown_tokens_are_errors() {
    assert_eq!(
        render("{foo}"),
        Err(FileNameError::UnknownToken("foo".to_string()))
    );
    assert_eq!(
        render("Snip_{DATE}"),
        Err(FileNameError::UnknownToken("DATE".to_string()))
    );
    assert_eq!(
        render("a{}b"),
        Err(FileNameError::UnknownToken(String::new()))
    );
    assert_eq!(
        render("{date}_{ time}"),
        Err(FileNameError::UnknownToken(" time".to_string()))
    );
    assert_eq!(
        render("{a{date}}"),
        Err(FileNameError::UnknownToken("a{date".to_string()))
    );
}

#[test]
fn unmatched_braces_are_literal_text() {
    assert_eq!(render("a{date").unwrap(), "a{date");
    assert_eq!(render("a}b").unwrap(), "a}b");
    assert_eq!(render("{date}}").unwrap(), "2026-03-07}");
}

#[test]
fn error_messages() {
    assert_eq!(
        FileNameError::UnknownToken("foo".to_string()).to_string(),
        "unknown file name token: {foo}"
    );
    assert_eq!(FileNameError::Empty.to_string(), "file name is empty");
}

#[test]
fn path_separators_colons_and_controls_become_underscores() {
    assert_eq!(render("a/b\\c:d").unwrap(), "a_b_c_d");
    assert_eq!(render("a\tb\nc\u{7f}d").unwrap(), "a_b_c_d");
    assert_eq!(render("../../etc/passwd").unwrap(), "_.._etc_passwd");
    // O controle vira `_` antes de aparar, então não some.
    assert_eq!(render("\t").unwrap(), "_");
}

#[test]
fn surrounding_spaces_and_leading_dots_are_removed() {
    assert_eq!(render("  tela  ").unwrap(), "tela");
    assert_eq!(render(".oculto").unwrap(), "oculto");
    assert_eq!(render("  ..oculto {date}  ").unwrap(), "oculto 2026-03-07");
    assert_eq!(render(". . x").unwrap(), "x");
    assert_eq!(render("fim.").unwrap(), "fim.");
    assert_eq!(render("meio . ponto").unwrap(), "meio . ponto");
}

#[test]
fn empty_results_are_errors() {
    for pattern in ["", "   ", "...", " . . ", "\u{a0}"] {
        assert_eq!(render(pattern), Err(FileNameError::Empty), "{pattern:?}");
    }
}

#[test]
fn names_are_limited_to_120_characters() {
    assert_eq!(MAX_FILE_NAME_CHARS, 120);
    let long = "a".repeat(200);
    assert_eq!(render(&long).unwrap(), "a".repeat(120));
    let exact = "b".repeat(120);
    assert_eq!(render(&exact).unwrap(), exact);
    // Conta caracteres, não bytes.
    let accented = "é".repeat(130);
    assert_eq!(render(&accented).unwrap(), "é".repeat(120));
    // O corte que termina em espaço é aparado de novo.
    let cut_on_space = format!("{} b", "a".repeat(119));
    assert_eq!(render(&cut_on_space).unwrap(), "a".repeat(119));
    // O limite vale depois de expandir os tokens.
    let tokens = "{date}".repeat(20);
    assert_eq!(render(&tokens).unwrap().chars().count(), 120);
}

#[test]
fn extensions_follow_the_image_format() {
    assert_eq!(
        file_name_with_extension(DEFAULT_FILE_NAME_PATTERN, &stamp(), ImageFormat::Png).unwrap(),
        "Snip_2026-03-07_09-05-02.png"
    );
    assert_eq!(
        file_name_with_extension(DEFAULT_FILE_NAME_PATTERN, &stamp(), ImageFormat::Jpeg).unwrap(),
        "Snip_2026-03-07_09-05-02.jpg"
    );
    // O limite de 120 vale para o nome sem a extensão.
    let long = "c".repeat(200);
    assert_eq!(
        file_name_with_extension(&long, &stamp(), ImageFormat::Png).unwrap(),
        format!("{}.png", "c".repeat(120))
    );
}

#[test]
fn extension_errors_pass_through() {
    assert_eq!(
        file_name_with_extension("{x}", &stamp(), ImageFormat::Png),
        Err(FileNameError::UnknownToken("x".to_string()))
    );
    assert_eq!(
        file_name_with_extension("  ", &stamp(), ImageFormat::Jpeg),
        Err(FileNameError::Empty)
    );
}

// ---------------------------------------------------------------------------
// Caminho único
// ---------------------------------------------------------------------------

#[test]
fn unique_path_without_collision() {
    assert_eq!(
        unique_in_caps(&[], "shot.png"),
        PathBuf::from("/caps/shot.png")
    );
    assert_eq!(
        unique_in_caps(&["other.png"], "shot.png"),
        PathBuf::from("/caps/shot.png")
    );
}

#[test]
fn unique_path_with_one_collision() {
    assert_eq!(
        unique_in_caps(&["shot.png"], "shot.png"),
        PathBuf::from("/caps/shot (2).png")
    );
}

#[test]
fn unique_path_with_two_collisions() {
    assert_eq!(
        unique_in_caps(&["shot.png", "shot (2).png"], "shot.png"),
        PathBuf::from("/caps/shot (3).png")
    );
}

#[test]
fn unique_path_takes_the_first_free_number() {
    assert_eq!(
        unique_in_caps(&["shot.png", "shot (3).png"], "shot.png"),
        PathBuf::from("/caps/shot (2).png")
    );
}

#[test]
fn unique_path_without_extension() {
    assert_eq!(unique_in_caps(&[], "notes"), PathBuf::from("/caps/notes"));
    assert_eq!(
        unique_in_caps(&["notes"], "notes"),
        PathBuf::from("/caps/notes (2)")
    );
    assert_eq!(
        unique_in_caps(&["notes", "notes (2)"], "notes"),
        PathBuf::from("/caps/notes (3)")
    );
}

#[test]
fn unique_path_uses_the_last_dot_and_ignores_a_leading_one() {
    assert_eq!(
        unique_in_caps(&["archive.tar.gz"], "archive.tar.gz"),
        PathBuf::from("/caps/archive.tar (2).gz")
    );
    assert_eq!(
        unique_in_caps(&[".hidden"], ".hidden"),
        PathBuf::from("/caps/.hidden (2)")
    );
}
