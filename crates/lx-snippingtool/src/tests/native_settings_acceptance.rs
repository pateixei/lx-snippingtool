//! Módulo: `native_settings_acceptance`
//! Objetivos: Testes de aceite da tarefa 2C.3 para o editor GTK/Libadwaita, compilados como
//! submódulo de `native_ui` só no Linux (`#[cfg(all(test, target_os = "linux"))] #[path =
//! "tests/native_settings_acceptance.rs"] mod native_settings_acceptance;`): o comando
//! `{"cmd":"settings"}` vira `NativeEditorEvent::OpenSettings`, os comandos antigos não mudam e o
//! script embutido tem o botão "Ajustes" (ícone de engrenagem, dica e posição logo depois de
//! History) no cabeçalho do editor.
//! Principais itens: testes de `parse_editor_event`, `NativeEditorEvent::OpenSettings` e do texto
//! de `NATIVE_GTK_SCRIPT`.
//! Última alteração: 2026-12-21

use super::{parse_editor_event, NativeEditorEvent, NATIVE_GTK_SCRIPT};

/// Posição de `needle` no script embutido, falhando o teste quando ausente.
/// Input: `needle` | Output: índice em bytes da primeira ocorrência.
fn position(needle: &str) -> usize {
    match NATIVE_GTK_SCRIPT.find(needle) {
        Some(index) => index,
        None => panic!("o script GTK não contém {needle:?}"),
    }
}

#[test]
fn settings_command_is_parsed() {
    assert_eq!(
        parse_editor_event(r#"{"cmd":"settings"}"#),
        Some(NativeEditorEvent::OpenSettings)
    );
    assert_eq!(
        parse_editor_event("  {\"cmd\": \"settings\"}\n"),
        Some(NativeEditorEvent::OpenSettings)
    );
}

#[test]
fn existing_commands_are_unchanged() {
    assert_eq!(
        parse_editor_event(r#"{"cmd":"new"}"#),
        Some(NativeEditorEvent::NewCapture)
    );
    assert_eq!(
        parse_editor_event(r#"{"cmd":"history"}"#),
        Some(NativeEditorEvent::OpenHistory)
    );
    assert_eq!(parse_editor_event(r#"{"cmd":"setting"}"#), None);
}

#[test]
fn gtk_header_has_the_settings_button() {
    position(r#"settings_btn, _, _ = make_icon_text_btn("settings", "Ajustes")"#);
    position("settings_btn.set_tooltip_text(");
    position(r#"trigger_host_cmd({"cmd": "settings"})"#);
}

#[test]
fn gtk_settings_icon_is_a_themed_template() {
    let start = position(r#""settings": '<svg"#);
    let line_end = match NATIVE_GTK_SCRIPT[start..].find('\n') {
        Some(offset) => start + offset,
        None => NATIVE_GTK_SCRIPT.len(),
    };
    let line = &NATIVE_GTK_SCRIPT[start..line_end];
    assert!(line.contains("{color}"), "{line}");
    assert!(line.contains("</svg>"), "{line}");
}

#[test]
fn gtk_settings_button_sits_between_history_and_undo() {
    let new = position("header.pack_start(new_btn)");
    let history = position("header.pack_start(history_btn)");
    let settings = position("header.pack_start(settings_btn)");
    let undo = position("header.pack_start(undo_redo_group)");
    assert!(new < history && history < settings && settings < undo);
}

#[test]
fn gtk_new_and_history_buttons_are_unchanged() {
    position(r#"new_btn, _, _ = make_icon_text_btn("new", "New")"#);
    position(r#"new_btn.connect("clicked", lambda _b: trigger_host_cmd({"cmd": "new"}))"#);
    position(r#"history_btn, _, _ = make_icon_text_btn("history", "History")"#);
    position(r#"history_btn.connect("clicked", lambda _b: trigger_host_cmd({"cmd": "history"}))"#);
}
