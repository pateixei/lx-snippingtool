//! Módulo: `home_i18n_acceptance`
//! Objetivos: Testes de aceite da tarefa 2D.3, compilados como submódulo de `home_view`
//! (`#[cfg(test)] #[path = "tests/home_i18n_acceptance.rs"] mod home_i18n_acceptance;`): a tela
//! inicial e os Ajustes usam o idioma resolvido de `AppConfig::language`, as mensagens do painel
//! saem no idioma, o idioma só muda depois de gravar, e o código da tela não tem mais textos fixos
//! em português (todos vêm de `lx_snip_core::i18n`), com dicas (`tooltip`) nos botões principais.
//! Principais itens: testes de `HomeScreen::language`, `HomeScreen::update` e do texto-fonte de
//! `home_view.rs`.
//! Última alteração: 2026-12-21

use lx_snip_core::config::AppConfig;
use lx_snip_core::i18n::{Language, LanguagePreference};
use lx_snip_core::prefs_form::SettingsEdit;
use lx_snip_core::settings::Stamp;

use super::{HomeScreen, HomeViewMessage};

/// Código-fonte de produção de `home_view.rs`: o texto antes do primeiro `#[cfg(test)]`, sem as
/// linhas de comentário (`//`, `///` e `//!`).
/// Input: nenhum | Output: as linhas de código, unidas por quebra de linha.
fn production_source() -> String {
    let full = include_str!("../home_view.rs");
    let code = match full.find("#[cfg(test)]") {
        Some(index) => &full[..index],
        None => full,
    };
    code.lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Data e hora fixas usadas pela prévia do nome de arquivo.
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

/// Tela com os Ajustes abertos no idioma pedido.
/// Input: `pref` | Output: `HomeScreen` com o painel aberto.
fn screen_in(pref: LanguagePreference) -> HomeScreen {
    let config = AppConfig {
        language: pref,
        ..AppConfig::default()
    };
    HomeScreen::new(&config, None, Vec::new()).with_settings_open(&stamp())
}

#[test]
fn fixed_preferences_choose_the_language() {
    assert_eq!(screen_in(LanguagePreference::En).language(), Language::En);
    assert_eq!(
        screen_in(LanguagePreference::PtBr).language(),
        Language::PtBr
    );
}

#[test]
fn panel_messages_follow_the_language() {
    let mut en = screen_in(LanguagePreference::En);
    assert!(en
        .update(HomeViewMessage::RestoreDefaults, &stamp())
        .is_none());
    assert_eq!(
        en.settings_status.as_deref(),
        Some("Defaults restored. Click Save to keep them.")
    );

    let mut en = screen_in(LanguagePreference::En);
    let _ = en.update(
        HomeViewMessage::SettingsSaved(Err("disk full".into())),
        &stamp(),
    );
    assert_eq!(
        en.settings_status.as_deref(),
        Some("Could not save: disk full")
    );

    let mut pt = screen_in(LanguagePreference::PtBr);
    let _ = pt.update(
        HomeViewMessage::SettingsSaved(Err("disco cheio".into())),
        &stamp(),
    );
    assert_eq!(
        pt.settings_status.as_deref(),
        Some("Não foi possível salvar: disco cheio")
    );
}

#[test]
fn file_name_errors_follow_the_language() {
    let mut en = screen_in(LanguagePreference::En);
    let _ = en.update(
        HomeViewMessage::Edit(SettingsEdit::FileNamePattern("{foo}".into())),
        &stamp(),
    );
    match &en.preview {
        Err(message) => assert!(
            message.starts_with("Unknown placeholder: {foo}"),
            "{message}"
        ),
        Ok(name) => panic!("prévia deveria falhar: {name}"),
    }
    assert!(en.update(HomeViewMessage::SaveSettings, &stamp()).is_none());
    match en.settings_status.as_deref() {
        Some(message) => assert!(message.starts_with("Unknown placeholder"), "{message}"),
        None => panic!("faltou a mensagem de erro"),
    }
}

#[test]
fn language_changes_only_after_saving() {
    let mut screen = screen_in(LanguagePreference::En);
    let _ = screen.update(
        HomeViewMessage::Edit(SettingsEdit::Language(LanguagePreference::PtBr)),
        &stamp(),
    );
    assert_eq!(screen.language(), Language::En, "só muda depois de gravar");
    let saved = AppConfig {
        language: LanguagePreference::PtBr,
        ..AppConfig::default()
    };
    let _ = screen.update(HomeViewMessage::SettingsSaved(Ok(saved)), &stamp());
    assert_eq!(screen.language(), Language::PtBr);
    assert_eq!(screen.settings_status.as_deref(), Some("Ajustes salvos."));
}

#[test]
fn source_has_no_hard_coded_portuguese_labels() {
    let src = production_source();
    for literal in [
        "\"Novo\"",
        "\"Gravar\"",
        "\"Abrir arquivo\"",
        "\"Colar\"",
        "\"Histórico\"",
        "\"Ajustes\"",
        "\"Recentes\"",
        "\"Voltar\"",
        "\"Salvar\"",
        "\"Restaurar padrões\"",
        "\"Tema\"",
        "\"Formato\"",
        "\"Modo privado\"",
        "\"Notificações\"",
        "\"Escolher…\"",
        "\"Usar padrão\"",
        "Ajustes salvos.",
        "Padrões restaurados",
        "Não foi possível salvar",
        "Nenhuma captura recente.",
        "Exemplo: {name}",
        "Qualidade {}",
        "mode_label",
        "timing_label",
        "after_label",
        "theme_label",
        "delay_label",
        "describe_file_name_error",
    ] {
        assert!(
            !src.contains(literal),
            "home_view.rs ainda contém {literal}"
        );
    }
}

#[test]
fn source_uses_the_catalog_tooltips_and_language_picker() {
    let src = production_source();
    for needle in [
        "lx_snip_core::i18n",
        "tooltip(",
        "Msg::TipOpenFile",
        "Msg::TipPaste",
        "Msg::TipHistory",
        "Msg::TipSettings",
        "Msg::TipNew",
        "Msg::TipRecord",
        "Msg::DropHint",
        "Msg::Language",
        "LANGUAGE_CHOICES",
        "SettingsEdit::Language",
    ] {
        assert!(src.contains(needle), "home_view.rs não contém {needle}");
    }
}
