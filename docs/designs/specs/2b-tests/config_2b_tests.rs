//! Módulo: `config_2b_tests`
//! Objetivos: Testes de aceite da tarefa 2B.1: opacidade do escurecimento do seletor em
//! `AppConfig` (padrão, migração, persistência, saneamento e conversão em alfa) e resolução do tema
//! escuro a partir de `ThemePreference`.
//! Principais itens: testes de `DEFAULT_OVERLAY_OPACITY`, `MAX_OVERLAY_OPACITY`,
//! `AppConfig::overlay_opacity`, `AppConfig::overlay_alpha` e `ThemePreference::resolve_dark`.
//! Última alteração: 2026-12-21

use std::path::PathBuf;

use lx_snip_core::config::{
    load_or_default_from, save_atomic_to, AppConfig, ThemePreference, DEFAULT_OVERLAY_OPACITY,
    MAX_OVERLAY_OPACITY,
};

/// Gera um caminho temporário exclusivo para este processo.
/// Input: `name` | Output: caminho em `temp_dir`.
fn temp_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("lx_snip_config2b_{}_{name}", std::process::id()))
}

/// Carrega a configuração a partir de um texto TOML gravado em arquivo temporário.
/// Input: `name` do arquivo e `contents` TOML | Output: `AppConfig` carregado.
fn load_from_text(name: &str, contents: &str) -> AppConfig {
    let path = temp_path(name);
    std::fs::write(&path, contents).unwrap();
    let loaded = load_or_default_from(&path);
    let _ = std::fs::remove_file(&path);
    loaded.unwrap()
}

/// Grava `config`, devolve o texto escrito e a configuração relida.
/// Input: `name` do arquivo e `config` | Output: `(texto TOML, AppConfig relido)`.
fn save_and_reload(name: &str, config: &AppConfig) -> (String, AppConfig) {
    let path = temp_path(name);
    save_atomic_to(config, &path).unwrap();
    let written = std::fs::read_to_string(&path).unwrap();
    let loaded = load_or_default_from(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    (written, loaded)
}

#[test]
fn opacity_constants_have_the_agreed_values() {
    assert_eq!(DEFAULT_OVERLAY_OPACITY, 38);
    assert_eq!(MAX_OVERLAY_OPACITY, 90);
}

#[test]
fn default_opacity_matches_the_current_overlay() {
    let config = AppConfig::default();
    assert_eq!(config.overlay_opacity, 38);
    // O seletor congelado usa hoje `Color::from_rgba(0.0, 0.0, 0.0, 0.38)`.
    assert_eq!(config.overlay_alpha(), 0.38_f32);
}

#[test]
fn legacy_file_without_the_key_gets_the_default_opacity() {
    let loaded = load_from_text("legacy.toml", "default_delay_secs = 3\n");
    assert_eq!(loaded.overlay_opacity, DEFAULT_OVERLAY_OPACITY);
    assert_eq!(loaded.default_delay_secs, 3);
}

#[test]
fn opacity_round_trips_and_is_written_as_a_number() {
    let config = AppConfig {
        overlay_opacity: 60,
        ..AppConfig::default()
    };
    let (written, loaded) = save_and_reload("opacity.toml", &config);
    assert_eq!(loaded, config);
    assert!(written.contains("overlay_opacity = 60"), "{written}");
}

#[test]
fn default_config_writes_the_opacity_key() {
    let (written, _) = save_and_reload("default-opacity.toml", &AppConfig::default());
    assert!(written.contains("overlay_opacity = 38"), "{written}");
}

#[test]
fn opacity_out_of_range_is_a_parse_error_only_beyond_u8() {
    // Dentro de `u8` o valor carrega como está; `sanitized` corrige depois.
    let loaded = load_from_text("high.toml", "overlay_opacity = 95\n");
    assert_eq!(loaded.overlay_opacity, 95);
    let path = temp_path("negative.toml");
    std::fs::write(&path, "overlay_opacity = -1\n").unwrap();
    let result = load_or_default_from(&path);
    let _ = std::fs::remove_file(&path);
    assert!(result.is_err());
}

#[test]
fn sanitized_caps_the_opacity_and_keeps_valid_values() {
    for (input, expected) in [(0u8, 0u8), (38, 38), (90, 90), (91, 90), (255, 90)] {
        let config = AppConfig {
            overlay_opacity: input,
            ..AppConfig::default()
        };
        assert_eq!(
            config.sanitized().overlay_opacity,
            expected,
            "input {input}"
        );
    }
}

#[test]
fn sanitized_does_not_touch_other_fields_when_fixing_opacity() {
    let config = AppConfig {
        overlay_opacity: 200,
        default_delay_secs: 5,
        jpeg_quality: 70,
        private_mode: true,
        ..AppConfig::default()
    };
    let clean = config.clone().sanitized();
    assert_eq!(
        clean,
        AppConfig {
            overlay_opacity: 90,
            ..config
        }
    );
    assert_eq!(clean.clone().sanitized(), clean);
}

#[test]
fn overlay_alpha_is_the_capped_percentage() {
    let alpha = |opacity: u8| {
        AppConfig {
            overlay_opacity: opacity,
            ..AppConfig::default()
        }
        .overlay_alpha()
    };
    assert_eq!(alpha(0), 0.0_f32);
    assert_eq!(alpha(50), 0.5_f32);
    assert_eq!(alpha(90), 0.9_f32);
    // Sem `sanitized`, o alfa também respeita o teto.
    assert_eq!(alpha(100), 0.9_f32);
    assert_eq!(alpha(255), 0.9_f32);
}

#[test]
fn theme_preference_resolves_dark_mode() {
    assert!(ThemePreference::System.resolve_dark(true));
    assert!(!ThemePreference::System.resolve_dark(false));
    assert!(!ThemePreference::Light.resolve_dark(true));
    assert!(!ThemePreference::Light.resolve_dark(false));
    assert!(ThemePreference::Dark.resolve_dark(true));
    assert!(ThemePreference::Dark.resolve_dark(false));
}
