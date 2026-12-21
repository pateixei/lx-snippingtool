//! Módulo: `home_settings_acceptance`
//! Objetivos: Testes de aceite da tarefa 2C.2, compilados como submódulo de `home_view`
//! (`#[cfg(test)] #[path = "tests/home_settings_acceptance.rs"] mod home_settings_acceptance;`):
//! `HomeScreen::with_settings_open` abre o painel de Ajustes com o rascunho das preferências
//! atuais, sem mensagens e com a prévia do nome de arquivo, preservando o estado da tela inicial,
//! e "Voltar" leva à tela inicial.
//! Principais itens: testes de `HomeScreen::with_settings_open`, `HomeScreen::update` e
//! `HomeViewMessage::CloseSettings`.
//! Última alteração: 2026-12-21

use std::path::PathBuf;

use lx_snip_core::config::AppConfig;
use lx_snip_core::home::RecentItem;
use lx_snip_core::settings::Stamp;

use super::{HomeScreen, HomeViewMessage};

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

/// Uma captura recente qualquer, para conferir que a lista é preservada.
/// Input: nenhum | Output: vetor com um `RecentItem`.
fn one_recent() -> Vec<RecentItem> {
    vec![RecentItem {
        path: PathBuf::from("/tmp/snip.png"),
        label: "agora há pouco".to_string(),
    }]
}

#[test]
fn with_settings_open_shows_the_panel_with_current_preferences() {
    let config = AppConfig {
        private_mode: false,
        ..AppConfig::default()
    };
    let screen = HomeScreen::new(&config, None, Vec::new()).with_settings_open(&stamp());
    let draft = match &screen.settings {
        Some(draft) => draft,
        None => panic!("o painel de Ajustes deveria estar aberto"),
    };
    assert_eq!(draft.current(), &config);
    assert!(!draft.is_dirty());
    assert!(screen.status.is_none());
    assert!(screen.settings_status.is_none());
    match &screen.preview {
        Ok(name) => assert!(name.ends_with(".png"), "{name}"),
        Err(message) => panic!("prévia inesperada: {message}"),
    }
}

#[test]
fn with_settings_open_preserves_home_state() {
    let public = AppConfig {
        private_mode: false,
        ..AppConfig::default()
    };
    let screen = HomeScreen::new(&public, None, one_recent()).with_settings_open(&stamp());
    assert!(!screen.home.is_private());
    assert_eq!(screen.home.recents().len(), 1);

    // Com `--private` (repassado ao filho), o modo privado continua valendo e os recentes somem.
    let private = HomeScreen::new(&public, Some(true), one_recent()).with_settings_open(&stamp());
    assert!(private.home.is_private());
    assert!(private.home.recents().is_empty());
}

#[test]
fn back_from_settings_returns_to_the_home_panel() {
    let mut screen =
        HomeScreen::new(&AppConfig::default(), None, Vec::new()).with_settings_open(&stamp());
    let effect = screen.update(HomeViewMessage::CloseSettings, &stamp());
    assert!(effect.is_none());
    assert!(screen.settings.is_none());
    assert!(screen.settings_status.is_none());
}

#[test]
fn new_still_starts_with_the_panel_closed() {
    let screen = HomeScreen::new(&AppConfig::default(), None, Vec::new());
    assert!(screen.settings.is_none());
}
