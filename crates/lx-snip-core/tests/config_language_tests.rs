//! Módulo: `config_language_tests`
//! Objetivos: Testes de aceite da tarefa 2D.2: a preferência de idioma (`language`) entra em
//! `AppConfig` com padrão `auto`, é lida e gravada em `config.toml` com os valores `"auto"`,
//! `"pt-BR"` e `"en"`, arquivos antigos sem a chave continuam carregando e o formulário de Ajustes
//! edita o campo com `SettingsEdit::Language`.
//! Principais itens: testes de `AppConfig::language`, `load_or_default_from`, `save_atomic_to`,
//! `SettingsDraft::apply` e `SettingsEdit::Language`.
//! Última alteração: 2026-12-21

use std::path::PathBuf;

use lx_snip_core::config::{load_or_default_from, save_atomic_to, AppConfig};
use lx_snip_core::i18n::LanguagePreference;
use lx_snip_core::prefs_form::{SettingsDraft, SettingsEdit};

/// Cria um diretório temporário único para o teste.
/// Input: `name` | Output: caminho do diretório criado.
fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "lx-2d2-{name}-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Grava `contents` em `config.toml` e carrega de volta.
/// Input: `name` e `contents` | Output: `AppConfig` carregado.
fn load_from_text(name: &str, contents: &str) -> AppConfig {
    let path = temp_dir(name).join("config.toml");
    std::fs::write(&path, contents).unwrap();
    load_or_default_from(&path).unwrap()
}

#[test]
fn default_is_auto() {
    assert_eq!(AppConfig::default().language, LanguagePreference::Auto);
}

#[test]
fn old_files_without_the_key_load_as_auto() {
    let cfg = load_from_text("old", "default_delay_secs = 3\ntheme = \"dark\"\n");
    assert_eq!(cfg.language, LanguagePreference::Auto);
    assert_eq!(cfg.default_delay_secs, 3);
}

#[test]
fn values_are_read() {
    assert_eq!(
        load_from_text("pt", "language = \"pt-BR\"\n").language,
        LanguagePreference::PtBr
    );
    assert_eq!(
        load_from_text("en", "language = \"en\"\n").language,
        LanguagePreference::En
    );
    assert_eq!(
        load_from_text("auto", "language = \"auto\"\n").language,
        LanguagePreference::Auto
    );
}

#[test]
fn unknown_value_is_an_error() {
    let path = temp_dir("bad").join("config.toml");
    std::fs::write(&path, "language = \"fr\"\n").unwrap();
    assert!(load_or_default_from(&path).is_err());
}

#[test]
fn values_are_written_and_round_trip() {
    for (pref, written) in [
        (LanguagePreference::Auto, "language = \"auto\""),
        (LanguagePreference::PtBr, "language = \"pt-BR\""),
        (LanguagePreference::En, "language = \"en\""),
    ] {
        let path = temp_dir("write").join("config.toml");
        let cfg = AppConfig {
            language: pref,
            ..AppConfig::default()
        };
        save_atomic_to(&cfg, &path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(written), "{text}");
        assert_eq!(load_or_default_from(&path).unwrap(), cfg);
    }
}

#[test]
fn sanitized_keeps_the_language() {
    let cfg = AppConfig {
        language: LanguagePreference::En,
        default_delay_secs: 7,
        ..AppConfig::default()
    }
    .sanitized();
    assert_eq!(cfg.language, LanguagePreference::En);
}

#[test]
fn settings_form_edits_the_language() {
    let mut draft = SettingsDraft::new(AppConfig::default());
    assert!(!draft.is_dirty());
    draft.apply(SettingsEdit::Language(LanguagePreference::PtBr));
    assert_eq!(draft.current().language, LanguagePreference::PtBr);
    assert!(draft.is_dirty());
    // Os demais campos não mudam.
    assert_eq!(
        AppConfig {
            language: LanguagePreference::Auto,
            ..draft.current().clone()
        },
        AppConfig::default()
    );
    draft.restore_defaults();
    assert_eq!(draft.current().language, LanguagePreference::Auto);
}
