//! Módulo: `drop_open_acceptance`
//! Objetivos: Testes de aceite da tarefa 2D.10, compilados como submódulo de `main`
//! (`#[cfg(test)] #[path = "tests/drop_open_acceptance.rs"] mod drop_open_acceptance;`): soltar
//! um PNG/JPEG na tela inicial carrega a imagem e outros formatos mostram aviso traduzido; as
//! janelas Iced escutam `Ctrl+O`, `Ctrl+V` e arquivos soltos; no editor, abrir outro arquivo
//! cria outro processo (`editor_command_args`) em vez de trocar a imagem aberta.
//! Principais itens: testes de `HomeViewMessage::FileDropped`, `HomeEffect::LoadFile` e do
//! texto-fonte de `main.rs`.
//! Última alteração: 2026-12-21

use std::path::PathBuf;

use lx_snip_core::config::AppConfig;
use lx_snip_core::i18n::LanguagePreference;
use lx_snip_core::settings::Stamp;

use crate::home_view::{HomeEffect, HomeScreen, HomeViewMessage};

/// Data e hora fixas.
/// Input: nenhum | Output: `Stamp` de 21/12/2026 10:30:05.
fn stamp() -> Stamp {
    Stamp {
        year: 2026,
        month: 12,
        day: 21,
        hour: 10,
        minute: 30,
        second: 5,
    }
}

/// Tela inicial em inglês, com o painel fechado.
/// Input: nenhum | Output: `HomeScreen`.
fn home_en() -> HomeScreen {
    let config = AppConfig {
        language: LanguagePreference::En,
        ..AppConfig::default()
    };
    HomeScreen::new(&config, None, Vec::new())
}

/// Código de produção de `main.rs` (antes do primeiro `#[cfg(test)]`).
/// Input: nenhum | Output: o texto.
fn main_source() -> &'static str {
    let full = include_str!("../main.rs");
    match full.find("#[cfg(test)]") {
        Some(index) => &full[..index],
        None => full,
    }
}

#[test]
fn dropping_a_supported_image_loads_it() {
    for name in ["/img/a.png", "/img/b.JPG", "/img/c.jpeg"] {
        let mut home = home_en();
        match home.update(HomeViewMessage::FileDropped(PathBuf::from(name)), &stamp()) {
            Some(HomeEffect::LoadFile(path)) => assert_eq!(path, PathBuf::from(name)),
            other => panic!("{name}: efeito inesperado {other:?}"),
        }
        assert!(home.status.is_none());
    }
}

#[test]
fn dropping_another_format_shows_a_translated_warning() {
    for name in ["/img/a.gif", "/docs/b.pdf", "/img/noext"] {
        let mut home = home_en();
        assert!(home
            .update(HomeViewMessage::FileDropped(PathBuf::from(name)), &stamp())
            .is_none());
        assert_eq!(
            home.status.as_deref(),
            Some("Unsupported format (use PNG or JPEG)."),
            "{name}"
        );
    }
}

#[test]
fn iced_windows_listen_to_shortcuts_and_drops() {
    let src = main_source();
    for needle in [
        "keyboard::Key::Character(\"o\") if mods.command()",
        "keyboard::Key::Character(\"v\") if mods.command()",
        "iced::window::Event::FileDropped",
        "AppMessage::OpenShortcut",
        "AppMessage::PasteShortcut",
        "AppMessage::FileDropped",
        "AppMessage::EditorFilePicked",
        "fn open_file_in_new_editor",
        "editor_command_args(",
        "fn spawn_capture<S: AsRef<std::ffi::OsStr>>",
    ] {
        assert!(src.contains(needle), "main.rs não contém {needle}");
    }
}
