//! Módulo: `home_tests`
//! Objetivos: Testes de aceite da tarefa 2B.6: estado da tela inicial (modo, atraso, modo privado),
//! intenções emitidas pelos botões Novo, Gravar, Abrir, Colar, Recentes, Histórico e Ajustes, e
//! ordenação/rotulagem das capturas recentes.
//! Principais itens: testes de `HomeState`, `HomeMessage`, `HomeIntent`, `RecentItem`,
//! `recent_items`, `age_label`, `mode_label`, `HOME_MODES` e `MAX_RECENTS`.
//! Última alteração: 2026-12-21

use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lx_snip_core::config::{AppConfig, CaptureMode};
use lx_snip_core::home::{
    age_label, mode_label, recent_items, HomeIntent, HomeMessage, HomeState, RecentItem,
    HOME_MODES, MAX_RECENTS,
};
use lx_snip_core::launch::CaptureCommand;
use lx_snip_core::storage::SnipEntry;

/// Instante de referência fixo para calcular idades.
/// Input: nenhum | Output: `SystemTime` arbitrário e estável.
fn now() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_800_000_000)
}

/// Cria uma entrada de histórico com idade relativa a `now()`.
/// Input: nome do arquivo e idade em segundos | Output: `SnipEntry`.
fn entry(name: &str, age_secs: u64) -> SnipEntry {
    SnipEntry {
        path: PathBuf::from(format!("/snips/{name}")),
        created_at: now() - Duration::from_secs(age_secs),
        byte_size: 10,
    }
}

/// Cria um item recente com o rótulo informado.
/// Input: nome do arquivo e rótulo | Output: `RecentItem`.
fn recent(name: &str, label: &str) -> RecentItem {
    RecentItem {
        path: PathBuf::from(format!("/snips/{name}")),
        label: label.to_string(),
    }
}

#[test]
fn constants_have_the_agreed_values() {
    assert_eq!(MAX_RECENTS, 8);
    assert_eq!(
        HOME_MODES,
        [
            CaptureMode::Rect,
            CaptureMode::Freeform,
            CaptureMode::Window,
            CaptureMode::Fullscreen
        ]
    );
}

#[test]
fn mode_labels_are_in_portuguese() {
    assert_eq!(mode_label(CaptureMode::Rect), "Retângulo");
    assert_eq!(mode_label(CaptureMode::Freeform), "Forma livre");
    assert_eq!(mode_label(CaptureMode::Window), "Janela");
    assert_eq!(mode_label(CaptureMode::Fullscreen), "Tela inteira");
    assert_eq!(mode_label(CaptureMode::Record), "Gravar tela");
}

#[test]
fn new_state_starts_from_preferences() {
    let config = AppConfig {
        default_mode: CaptureMode::Window,
        default_delay_secs: 5,
        ..AppConfig::default()
    };
    let home = HomeState::new(&config, None);
    assert_eq!(home.mode(), CaptureMode::Window);
    assert_eq!(home.delay_secs(), 5);
    assert!(!home.is_private());
}

#[test]
fn new_state_never_starts_in_record_mode_or_with_an_invalid_delay() {
    let config = AppConfig {
        default_mode: CaptureMode::Record,
        default_delay_secs: 7,
        ..AppConfig::default()
    };
    let home = HomeState::new(&config, None);
    assert_eq!(home.mode(), CaptureMode::Rect);
    assert_eq!(home.delay_secs(), 0);
}

#[test]
fn private_comes_from_the_override_or_the_preference() {
    let private_prefs = AppConfig {
        private_mode: true,
        ..AppConfig::default()
    };
    assert!(HomeState::new(&private_prefs, None).is_private());
    assert!(HomeState::new(&AppConfig::default(), Some(true)).is_private());
    assert!(!HomeState::new(&private_prefs, Some(false)).is_private());
}

#[test]
fn selecting_mode_and_delay_changes_state_without_intents() {
    let mut home = HomeState::new(&AppConfig::default(), None);
    assert_eq!(
        home.update(HomeMessage::SelectMode(CaptureMode::Freeform)),
        None
    );
    assert_eq!(home.mode(), CaptureMode::Freeform);
    assert_eq!(home.update(HomeMessage::SelectDelay(10)), None);
    assert_eq!(home.delay_secs(), 10);
}

#[test]
fn invalid_selections_are_ignored() {
    let mut home = HomeState::new(&AppConfig::default(), None);
    home.update(HomeMessage::SelectMode(CaptureMode::Fullscreen));
    home.update(HomeMessage::SelectDelay(3));
    assert_eq!(
        home.update(HomeMessage::SelectMode(CaptureMode::Record)),
        None
    );
    assert_eq!(home.update(HomeMessage::SelectDelay(4)), None);
    assert_eq!(home.mode(), CaptureMode::Fullscreen);
    assert_eq!(home.delay_secs(), 3);
}

#[test]
fn new_starts_a_capture_with_the_selected_mode_and_delay() {
    let mut home = HomeState::new(&AppConfig::default(), None);
    home.update(HomeMessage::SelectMode(CaptureMode::Window));
    home.update(HomeMessage::SelectDelay(5));
    assert_eq!(
        home.update(HomeMessage::New),
        Some(HomeIntent::StartCapture(CaptureCommand {
            mode: CaptureMode::Window,
            delay_secs: 5,
            private: false,
        }))
    );
}

#[test]
fn record_starts_a_recording_without_delay() {
    let mut home = HomeState::new(&AppConfig::default(), None);
    home.update(HomeMessage::SelectDelay(10));
    assert_eq!(
        home.update(HomeMessage::Record),
        Some(HomeIntent::StartCapture(CaptureCommand {
            mode: CaptureMode::Record,
            delay_secs: 0,
            private: false,
        }))
    );
    // Gravar não muda o modo escolhido para recortes.
    assert_eq!(home.mode(), CaptureMode::Rect);
}

#[test]
fn private_flag_is_forwarded_only_when_it_came_from_the_command_line() {
    let private_prefs = AppConfig {
        private_mode: true,
        ..AppConfig::default()
    };
    // Pela preferência, o processo filho lê a própria configuração: nada a repassar.
    let mut from_prefs = HomeState::new(&private_prefs, None);
    assert_eq!(
        from_prefs.update(HomeMessage::New),
        Some(HomeIntent::StartCapture(CaptureCommand {
            mode: CaptureMode::Rect,
            delay_secs: 0,
            private: false,
        }))
    );
    let mut from_cli = HomeState::new(&AppConfig::default(), Some(true));
    assert_eq!(
        from_cli.update(HomeMessage::Record),
        Some(HomeIntent::StartCapture(CaptureCommand {
            mode: CaptureMode::Record,
            delay_secs: 0,
            private: true,
        }))
    );
}

#[test]
fn simple_buttons_map_to_intents() {
    let mut home = HomeState::new(&AppConfig::default(), None);
    assert_eq!(
        home.update(HomeMessage::OpenFile),
        Some(HomeIntent::PickFile)
    );
    assert_eq!(home.update(HomeMessage::Paste), Some(HomeIntent::Paste));
    assert_eq!(
        home.update(HomeMessage::OpenHistory),
        Some(HomeIntent::OpenHistory)
    );
    assert_eq!(
        home.update(HomeMessage::OpenSettings),
        Some(HomeIntent::OpenSettings)
    );
}

#[test]
fn opening_a_recent_requires_a_visible_listed_item() {
    let mut home = HomeState::new(&AppConfig::default(), None);
    home.set_recents(vec![recent("a.png", "agora há pouco")]);
    assert_eq!(
        home.update(HomeMessage::OpenRecent(PathBuf::from("/snips/a.png"))),
        Some(HomeIntent::OpenEditor(PathBuf::from("/snips/a.png")))
    );
    assert_eq!(
        home.update(HomeMessage::OpenRecent(PathBuf::from("/etc/passwd"))),
        None
    );
}

#[test]
fn private_mode_hides_recents() {
    let mut home = HomeState::new(&AppConfig::default(), Some(true));
    home.set_recents(vec![recent("a.png", "agora há pouco")]);
    assert!(home.recents().is_empty());
    assert_eq!(
        home.update(HomeMessage::OpenRecent(PathBuf::from("/snips/a.png"))),
        None
    );
}

#[test]
fn config_changes_update_privacy_but_keep_the_choices() {
    let mut home = HomeState::new(&AppConfig::default(), None);
    home.update(HomeMessage::SelectMode(CaptureMode::Freeform));
    home.update(HomeMessage::SelectDelay(3));
    home.set_recents(vec![recent("a.png", "há 2 min")]);
    let private_prefs = AppConfig {
        private_mode: true,
        default_mode: CaptureMode::Window,
        default_delay_secs: 10,
        ..AppConfig::default()
    };
    home.config_changed(&private_prefs);
    assert!(home.is_private());
    assert!(home.recents().is_empty());
    assert_eq!(home.mode(), CaptureMode::Freeform);
    assert_eq!(home.delay_secs(), 3);
    home.config_changed(&AppConfig::default());
    assert!(!home.is_private());
    assert_eq!(home.recents(), &[recent("a.png", "há 2 min")]);
}

#[test]
fn command_line_override_survives_config_changes() {
    let mut home = HomeState::new(&AppConfig::default(), Some(true));
    home.config_changed(&AppConfig::default());
    assert!(home.is_private());
}

#[test]
fn age_labels() {
    assert_eq!(age_label(0), "agora há pouco");
    assert_eq!(age_label(59), "agora há pouco");
    assert_eq!(age_label(60), "há 1 min");
    assert_eq!(age_label(3_599), "há 59 min");
    assert_eq!(age_label(3_600), "há 1 h");
    assert_eq!(age_label(86_399), "há 23 h");
    assert_eq!(age_label(86_400), "há 1 dia");
    assert_eq!(age_label(2 * 86_400 - 1), "há 1 dia");
    assert_eq!(age_label(2 * 86_400), "há 2 dias");
    assert_eq!(age_label(400 * 86_400), "há 400 dias");
}

#[test]
fn recents_are_sorted_newest_first_and_limited() {
    let entries = vec![
        entry("old.png", 5 * 86_400),
        entry("new.png", 30),
        entry("mid.png", 2 * 3_600),
    ];
    assert_eq!(
        recent_items(&entries, now(), 2),
        vec![
            recent("new.png", "agora há pouco"),
            recent("mid.png", "há 2 h")
        ]
    );
    assert_eq!(recent_items(&entries, now(), MAX_RECENTS).len(), 3);
    assert!(recent_items(&entries, now(), 0).is_empty());
    assert!(recent_items(&[], now(), MAX_RECENTS).is_empty());
}

#[test]
fn recents_ties_keep_the_input_order() {
    let entries = vec![entry("b.png", 120), entry("a.png", 120)];
    assert_eq!(
        recent_items(&entries, now(), MAX_RECENTS),
        vec![recent("b.png", "há 2 min"), recent("a.png", "há 2 min")]
    );
}

#[test]
fn recents_from_the_future_are_labelled_as_new() {
    let future = SnipEntry {
        path: PathBuf::from("/snips/future.png"),
        created_at: now() + Duration::from_secs(3_600),
        byte_size: 1,
    };
    assert_eq!(
        recent_items(&[future], now(), MAX_RECENTS),
        vec![recent("future.png", "agora há pouco")]
    );
}
