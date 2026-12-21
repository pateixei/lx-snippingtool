//! Módulo: `save_plan_tests`
//! Objetivos: Testes de aceite da tarefa 2B.3: conversão de instante Unix + fuso em `Stamp`, leitura
//! do deslocamento UTC, pasta padrão de salvamento, sugestão de nome/pasta a partir das
//! preferências, formato final do arquivo escolhido e regras de persistência do modo privado.
//! Principais itens: testes de `stamp_from_unix`, `parse_utc_offset`, `default_save_dir`,
//! `SaveSuggestion`, `suggest_save`, `export_for_chosen_path`, `history_write_allowed` e
//! `recents_visible`.
//! Última alteração: 2026-12-21

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use lx_snip_core::config::{AppConfig, ImageFormat};
use lx_snip_core::export::ExportFormat;
use lx_snip_core::save_plan::{
    default_save_dir, export_for_chosen_path, history_write_allowed, parse_utc_offset,
    recents_visible, stamp_from_unix, suggest_save, SaveSuggestion,
};
use lx_snip_core::settings::Stamp;

/// Monta um `Stamp` a partir dos seis componentes.
/// Input: ano, mês, dia, hora, minuto e segundo | Output: `Stamp`.
fn stamp(year: u16, month: u8, day: u8, hour: u8, minute: u8, second: u8) -> Stamp {
    Stamp {
        year,
        month,
        day,
        hour,
        minute,
        second,
    }
}

/// Predicado de existência que consulta um conjunto fixo de caminhos.
/// Input: caminhos existentes | Output: closure `Fn(&Path) -> bool`.
fn existing(paths: &[&str]) -> impl Fn(&Path) -> bool {
    let set: HashSet<PathBuf> = paths.iter().map(PathBuf::from).collect();
    move |p: &Path| set.contains(p)
}

/// Predicado de existência que sempre responde `false`.
/// Input: caminho ignorado | Output: `false`.
fn nothing_exists(_: &Path) -> bool {
    false
}

#[test]
fn stamp_from_unix_epoch_and_known_instants() {
    assert_eq!(stamp_from_unix(0, 0), stamp(1970, 1, 1, 0, 0, 0));
    assert_eq!(
        stamp_from_unix(1_700_000_000, 0),
        stamp(2023, 11, 14, 22, 13, 20)
    );
    assert_eq!(stamp_from_unix(951_868_800, 0), stamp(2000, 3, 1, 0, 0, 0));
    assert_eq!(
        stamp_from_unix(1_709_208_000, 0),
        stamp(2024, 2, 29, 12, 0, 0)
    );
    assert_eq!(
        stamp_from_unix(1_735_689_599, 0),
        stamp(2024, 12, 31, 23, 59, 59)
    );
}

#[test]
fn stamp_from_unix_applies_the_offset_across_days_and_years() {
    assert_eq!(
        stamp_from_unix(1_700_000_000, -10_800),
        stamp(2023, 11, 14, 19, 13, 20)
    );
    assert_eq!(
        stamp_from_unix(1_735_689_599, 3_600),
        stamp(2025, 1, 1, 0, 59, 59)
    );
    assert_eq!(
        stamp_from_unix(1_704_067_200, 19_800),
        stamp(2024, 1, 1, 5, 30, 0)
    );
}

#[test]
fn stamp_from_unix_handles_instants_before_the_epoch() {
    assert_eq!(stamp_from_unix(-1, 0), stamp(1969, 12, 31, 23, 59, 59));
    assert_eq!(stamp_from_unix(0, -3_600), stamp(1969, 12, 31, 23, 0, 0));
}

#[test]
fn stamp_from_unix_clamps_years_outside_u16() {
    // Ano negativo vira 0; ano acima de 65535 vira 65535. Não entra em pânico.
    assert_eq!(stamp_from_unix(-100_000_000_000, 0).year, 0);
    assert_eq!(stamp_from_unix(4_000_000_000_000, 0).year, u16::MAX);
    let _ = stamp_from_unix(i64::MIN, i32::MIN);
    let _ = stamp_from_unix(i64::MAX, i32::MAX);
}

#[test]
fn parse_utc_offset_reads_date_output() {
    assert_eq!(parse_utc_offset("+0000"), Some(0));
    assert_eq!(parse_utc_offset("-0300\n"), Some(-10_800));
    assert_eq!(parse_utc_offset("  +0530  "), Some(19_800));
    assert_eq!(parse_utc_offset("+05:30"), Some(19_800));
    assert_eq!(parse_utc_offset("-09:30"), Some(-34_200));
    assert_eq!(parse_utc_offset("+1400"), Some(50_400));
    assert_eq!(parse_utc_offset("-1200"), Some(-43_200));
}

#[test]
fn parse_utc_offset_rejects_anything_else() {
    for raw in [
        "", "Z", "0300", "+3", "+030", "+03000", "+1500", "+0060", "+-300", "++0300", "+03-00",
        "+ab00", "UTC", "+03:0", "+3:00", "−0300", "+0é0", "+é:00",
    ] {
        assert_eq!(parse_utc_offset(raw), None, "{raw:?}");
    }
}

#[test]
fn default_save_dir_prefers_pictures_screenshots_then_home() {
    assert_eq!(
        default_save_dir(
            Some(Path::new("/home/u/Imagens")),
            Some(Path::new("/home/u"))
        ),
        Some(PathBuf::from("/home/u/Imagens/Screenshots"))
    );
    assert_eq!(
        default_save_dir(None, Some(Path::new("/home/u"))),
        Some(PathBuf::from("/home/u"))
    );
    assert_eq!(default_save_dir(None, None), None);
}

#[test]
fn suggestion_uses_preferences_folder_pattern_and_format() {
    let config = AppConfig {
        save_dir: Some(PathBuf::from("/data/caps")),
        file_name_pattern: "Captura {date}".to_string(),
        image_format: ImageFormat::Jpeg,
        ..AppConfig::default()
    };
    let suggestion = suggest_save(
        &config,
        Some(Path::new("/home/u/Pictures/Screenshots")),
        &stamp(2026, 3, 7, 14, 5, 9),
        nothing_exists,
    );
    assert_eq!(
        suggestion,
        SaveSuggestion {
            dir: Some(PathBuf::from("/data/caps")),
            file_name: "Captura 2026-03-07.jpg".to_string(),
        }
    );
}

#[test]
fn suggestion_falls_back_to_the_platform_folder() {
    let suggestion = suggest_save(
        &AppConfig::default(),
        Some(Path::new("/home/u/Pictures/Screenshots")),
        &stamp(2026, 3, 7, 14, 5, 9),
        nothing_exists,
    );
    assert_eq!(
        suggestion,
        SaveSuggestion {
            dir: Some(PathBuf::from("/home/u/Pictures/Screenshots")),
            file_name: "Snip_2026-03-07_14-05-09.png".to_string(),
        }
    );
}

#[test]
fn suggestion_ignores_an_empty_save_dir() {
    let config = AppConfig {
        save_dir: Some(PathBuf::new()),
        ..AppConfig::default()
    };
    let suggestion = suggest_save(
        &config,
        Some(Path::new("/p")),
        &stamp(2026, 3, 7, 14, 5, 9),
        nothing_exists,
    );
    assert_eq!(suggestion.dir, Some(PathBuf::from("/p")));
}

#[test]
fn suggestion_without_any_folder_keeps_the_plain_name() {
    let suggestion = suggest_save(
        &AppConfig::default(),
        None,
        &stamp(2026, 3, 7, 14, 5, 9),
        |_: &Path| true,
    );
    assert_eq!(
        suggestion,
        SaveSuggestion {
            dir: None,
            file_name: "Snip_2026-03-07_14-05-09.png".to_string(),
        }
    );
}

#[test]
fn suggestion_picks_a_free_name_in_the_folder() {
    let exists = existing(&[
        "/p/Snip_2026-03-07_14-05-09.png",
        "/p/Snip_2026-03-07_14-05-09 (2).png",
    ]);
    let suggestion = suggest_save(
        &AppConfig::default(),
        Some(Path::new("/p")),
        &stamp(2026, 3, 7, 14, 5, 9),
        exists,
    );
    assert_eq!(suggestion.file_name, "Snip_2026-03-07_14-05-09 (3).png");
}

#[test]
fn invalid_saved_pattern_falls_back_to_the_default_pattern() {
    for pattern in ["{foo}", "   ", "", "///"] {
        let config = AppConfig {
            file_name_pattern: pattern.to_string(),
            image_format: ImageFormat::Jpeg,
            ..AppConfig::default()
        };
        let suggestion = suggest_save(
            &config,
            Some(Path::new("/p")),
            &stamp(2026, 3, 7, 14, 5, 9),
            nothing_exists,
        );
        let expected = if pattern == "///" {
            // "///" é válido: vira "___" no saneamento.
            "___.jpg"
        } else {
            "Snip_2026-03-07_14-05-09.jpg"
        };
        assert_eq!(suggestion.file_name, expected, "pattern {pattern:?}");
    }
}

#[test]
fn chosen_png_and_jpeg_paths_keep_their_extension() {
    let config = AppConfig {
        image_format: ImageFormat::Jpeg,
        jpeg_quality: 60,
        ..AppConfig::default()
    };
    assert_eq!(
        export_for_chosen_path(Path::new("/d/a.png"), &config, nothing_exists),
        (PathBuf::from("/d/a.png"), ExportFormat::Png)
    );
    assert_eq!(
        export_for_chosen_path(Path::new("/d/a.PNG"), &config, nothing_exists),
        (PathBuf::from("/d/a.PNG"), ExportFormat::Png)
    );
    let png_prefs = AppConfig {
        jpeg_quality: 60,
        ..AppConfig::default()
    };
    assert_eq!(
        export_for_chosen_path(Path::new("/d/a.jpg"), &png_prefs, nothing_exists),
        (
            PathBuf::from("/d/a.jpg"),
            ExportFormat::Jpeg { quality: 60 }
        )
    );
    assert_eq!(
        export_for_chosen_path(Path::new("/d/a.JPEG"), &png_prefs, nothing_exists),
        (
            PathBuf::from("/d/a.JPEG"),
            ExportFormat::Jpeg { quality: 60 }
        )
    );
}

#[test]
fn chosen_jpeg_quality_is_clamped() {
    let config = AppConfig {
        jpeg_quality: 0,
        ..AppConfig::default()
    };
    assert_eq!(
        export_for_chosen_path(Path::new("/d/a.jpg"), &config, nothing_exists).1,
        ExportFormat::Jpeg { quality: 1 }
    );
}

#[test]
fn an_existing_chosen_file_is_overwritten_when_the_user_typed_the_extension() {
    // O diálogo já confirmou a substituição: o caminho escolhido é mantido.
    let exists = existing(&["/d/a.png"]);
    assert_eq!(
        export_for_chosen_path(Path::new("/d/a.png"), &AppConfig::default(), exists),
        (PathBuf::from("/d/a.png"), ExportFormat::Png)
    );
}

#[test]
fn missing_or_unknown_extension_gets_the_preferred_one_appended() {
    let jpeg = AppConfig {
        image_format: ImageFormat::Jpeg,
        jpeg_quality: 75,
        ..AppConfig::default()
    };
    assert_eq!(
        export_for_chosen_path(Path::new("/d/shot"), &jpeg, nothing_exists),
        (
            PathBuf::from("/d/shot.jpg"),
            ExportFormat::Jpeg { quality: 75 }
        )
    );
    assert_eq!(
        export_for_chosen_path(
            Path::new("/d/shot.v2"),
            &AppConfig::default(),
            nothing_exists
        ),
        (PathBuf::from("/d/shot.v2.png"), ExportFormat::Png)
    );
    assert_eq!(
        export_for_chosen_path(
            Path::new("/d/shot.webp"),
            &AppConfig::default(),
            nothing_exists
        ),
        (PathBuf::from("/d/shot.webp.png"), ExportFormat::Png)
    );
}

#[test]
fn an_appended_name_never_overwrites_an_existing_file() {
    let exists = existing(&["/d/shot.png", "/d/shot (2).png"]);
    assert_eq!(
        export_for_chosen_path(Path::new("/d/shot"), &AppConfig::default(), exists),
        (PathBuf::from("/d/shot (3).png"), ExportFormat::Png)
    );
}

#[test]
fn private_mode_blocks_history_and_recents_only() {
    assert!(history_write_allowed(true, false));
    assert!(!history_write_allowed(true, true));
    assert!(!history_write_allowed(false, false));
    assert!(!history_write_allowed(false, true));
    assert!(recents_visible(false));
    assert!(!recents_visible(true));
}
