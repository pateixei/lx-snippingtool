//! Módulo: `preferences_tests`
//! Objetivos: Testes de aceite das preferências de destino e notificação (entrega 1D).
//! Principais itens: testes de `AppConfig`.
//! Última alteração: 2026-12-19

use lx_snip_core::config::{load_or_default_from, save_atomic_to, AppConfig};
use lx_snip_core::delivery::AfterCapture;

/// Gera um caminho temporário exclusivo.
/// Input: `name` | Output: caminho em `temp_dir`.
fn temp_path(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("lx_snip_pref_{}_{name}", std::process::id()))
}

#[test]
fn defaults_keep_the_current_behaviour() {
    let config = AppConfig::default();
    assert_eq!(config.after_capture, None);
    assert!(config.notify);
}

#[test]
fn legacy_files_do_not_enable_or_disable_anything() {
    let path = temp_path("legacy.toml");
    assert!(std::fs::write(&path, "auto_copy = false\n").is_ok());
    let loaded = load_or_default_from(&path);
    let _ = std::fs::remove_file(&path);
    assert!(matches!(&loaded, Ok(c) if !c.auto_copy
        && !c.save_original_to_history
        && c.after_capture.is_none()
        && c.notify));
}

#[test]
fn new_keys_are_read_and_written() {
    let path = temp_path("new.toml");
    assert!(std::fs::write(&path, "after_capture = \"copy-edit\"\nnotify = false\n").is_ok());
    let loaded = load_or_default_from(&path);
    assert!(
        matches!(&loaded, Ok(c) if c.after_capture == Some(AfterCapture::CopyEdit)
        && !c.notify)
    );
    if let Ok(config) = loaded {
        assert!(save_atomic_to(&config, &path).is_ok());
        assert!(matches!(load_or_default_from(&path), Ok(again) if again == config));
    }
    let _ = std::fs::remove_file(&path);
}
