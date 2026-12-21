//! Módulo: `editor_settings_acceptance`
//! Objetivos: Testes de aceite da tarefa 2C.3 para o editor Iced, compilados como submódulo de
//! `main` (`#[cfg(test)] #[path = "tests/editor_settings_acceptance.rs"] mod
//! editor_settings_acceptance;`): a mensagem `EditorMessage::OpenSettings` devolve
//! `EditorAction::OpenSettings` sem tocar na cena, os botões New e History continuam com as ações de
//! antes, e o ícone `ICON_SETTINGS` é um SVG tintável como os demais.
//! Principais itens: testes de `EditorState::update`, `EditorMessage::OpenSettings`,
//! `EditorAction::OpenSettings` e `icons::ICON_SETTINGS`.
//! Última alteração: 2026-12-21

use crate::editor::{EditorAction, EditorMessage, EditorState};
use crate::icons;

/// Editor com uma imagem 2x2 transparente.
/// Input: nenhum | Output: `EditorState` novo.
fn tiny_editor() -> EditorState {
    EditorState::new(vec![0; 2 * 2 * 4], 2, 2)
}

#[test]
fn open_settings_asks_the_host_to_open_settings() {
    let mut editor = tiny_editor();
    let action = editor.update(EditorMessage::OpenSettings);
    assert!(
        matches!(action, Some(EditorAction::OpenSettings)),
        "{action:?}"
    );
}

#[test]
fn open_settings_keeps_the_scene_and_the_image() {
    let mut editor = tiny_editor();
    let undo_before = editor.scene.can_undo();
    let _ = editor.update(EditorMessage::OpenSettings);
    assert_eq!(editor.scene.can_undo(), undo_before);
    assert_eq!((editor.width, editor.height), (2, 2));
    assert_eq!(editor.base_rgba.len(), 16);
}

#[test]
fn new_and_history_keep_their_actions() {
    let mut editor = tiny_editor();
    assert!(matches!(
        editor.update(EditorMessage::NewCapture),
        Some(EditorAction::NewCapture)
    ));
    let mut editor = tiny_editor();
    assert!(matches!(
        editor.update(EditorMessage::OpenHistory),
        Some(EditorAction::OpenHistory)
    ));
}

#[test]
fn settings_icon_is_a_tintable_svg() {
    let svg = String::from_utf8_lossy(icons::ICON_SETTINGS);
    assert!(svg.starts_with("<svg"), "{svg}");
    assert!(svg.contains("viewBox=\"0 0 16 16\""), "{svg}");
    assert!(svg.contains("currentColor"), "{svg}");
    assert!(svg.trim_end().ends_with("</svg>"), "{svg}");
}
