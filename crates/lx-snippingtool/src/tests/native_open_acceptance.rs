//! Módulo: `native_open_acceptance`
//! Objetivos: Testes de aceite da tarefa 2D.11 para o editor GTK/Libadwaita, compilados como
//! submódulo de `native_ui` só no Linux (`#[cfg(all(test, target_os = "linux"))] #[path =
//! "tests/native_open_acceptance.rs"] mod native_open_acceptance;`): os comandos `open` e
//! `open_path` viram `NativeEditorEvent::OpenFile` e `NativeEditorEvent::OpenPath`, os comandos
//! antigos não mudam, e o script embutido envia `open` no `Ctrl+O` e `open_path` ao soltar um
//! arquivo (`Gtk.DropTarget` de `Gio.File`) na janela do editor.
//! Principais itens: testes de `parse_editor_event` e do texto de `NATIVE_GTK_SCRIPT`.
//! Última alteração: 2026-12-21

use std::path::PathBuf;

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
fn open_commands_are_parsed() {
    assert_eq!(
        parse_editor_event(r#"{"cmd":"open"}"#),
        Some(NativeEditorEvent::OpenFile)
    );
    assert_eq!(
        parse_editor_event(r#"{"cmd": "open_path", "path": "/img/a b.png"}"#),
        Some(NativeEditorEvent::OpenPath(PathBuf::from("/img/a b.png")))
    );
    assert_eq!(parse_editor_event(r#"{"cmd":"open_path"}"#), None);
    assert_eq!(parse_editor_event(r#"{"cmd":"open_path","path":3}"#), None);
}

#[test]
fn existing_commands_are_unchanged() {
    assert_eq!(
        parse_editor_event(r#"{"cmd":"settings"}"#),
        Some(NativeEditorEvent::OpenSettings)
    );
    assert_eq!(
        parse_editor_event(r#"{"cmd":"save"}"#),
        Some(NativeEditorEvent::Save)
    );
    assert_eq!(
        parse_editor_event(r#"{"cmd":"close"}"#),
        Some(NativeEditorEvent::Closed)
    );
}

#[test]
fn ctrl_o_sends_open_in_the_editor() {
    let editor = position("def build_editor(");
    let save = position(r#"trigger_host_cmd({"cmd": "save"})"#);
    let open_key = position("if ctrl and keyval in (Gdk.KEY_o, Gdk.KEY_O):");
    let open_cmd = position(r#"trigger_host_cmd({"cmd": "open"})"#);
    assert!(editor < save && save < open_key && open_key < open_cmd);
    assert_eq!(
        NATIVE_GTK_SCRIPT
            .matches(r#"trigger_host_cmd({"cmd": "open"})"#)
            .count(),
        1
    );
}

#[test]
fn dropping_a_file_sends_open_path() {
    let editor = position("def build_editor(");
    let target = position("Gtk.DropTarget.new(Gio.File, Gdk.DragAction.COPY)");
    let send = position(r#"trigger_host_cmd({"cmd": "open_path", "path": path})"#);
    let attach = position("win.add_controller(drop_target)");
    assert!(editor < target && target < send && send < attach);
}
