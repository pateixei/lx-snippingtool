# Tarefa 2D.11 — `Ctrl+O` e arrastar e soltar no editor GTK/Libadwaita

Pré-requisitos: 2D.10 concluída (`open_file_in_new_editor` e `EditorFilePicked` existem).
Tipo de tarefa: **`app`**.

Teste de aceite (o agente principal copia e commita antes):
`docs/designs/specs/2d-tests/native_open_acceptance.rs` →
`crates/lx-snippingtool/src/tests/native_open_acceptance.rs`. **Você** acrescenta no fim de
`native_ui.rs`, depois do bloco de `native_settings_acceptance`:

```rust
#[cfg(all(test, target_os = "linux"))]
#[path = "tests/native_open_acceptance.rs"]
mod native_open_acceptance;
```

Arquivos que você pode alterar:
- `crates/lx-snippingtool/src/native_ui_gtk.py` (dois trechos, Parte A);
- `crates/lx-snippingtool/src/native_ui.rs`;
- `crates/lx-snippingtool/src/main.rs` (dois braços, Parte C).

Não toque em testes existentes, em `editor.rs`, `home_view.rs`, no núcleo nem em `Cargo.toml`.
Mudanças pequenas e localizadas no Python: nada além dos dois trechos.

Siga o `AGENTS.md` nos `.rs`. Proibido em linhas novas: `.unwrap()`/`.expect()` fora de testes,
`unsafe`, `#[allow(...)]`, `todo!`, `dbg!`.

## Parte A — `native_ui_gtk.py` (dentro de `build_editor`)

1. No `on_key_pressed` do editor (o que trata `Ctrl+Z`, `Ctrl+C`, `Ctrl+S` e zoom), logo
   **depois** do bloco de `Ctrl+S`:

   ```python
           if ctrl and keyval in (Gdk.KEY_o, Gdk.KEY_O):
               trigger_host_cmd({"cmd": "open"})
               return True
   ```

2. Logo depois de `win.add_controller(key_ctrl)` desse mesmo editor (antes de
   `def on_close_request`):

   ```python

       drop_target = Gtk.DropTarget.new(Gio.File, Gdk.DragAction.COPY)

       def on_drop(_target, value, _x, _y):
           path = value.get_path() if value is not None else None
           if not path:
               return False
           trigger_host_cmd({"cmd": "open_path", "path": path})
           return True

       drop_target.connect("drop", on_drop)
       win.add_controller(drop_target)
   ```

   `Gio` já é importado no topo do script. Arquivos sem caminho local (`get_path()` vazio, p. ex.
   vindos de rede) são recusados (`return False`). O filtro de formato fica no Rust.

## Parte B — `native_ui.rs`

1. `NativeEditorEvent` (o enum público, fora do módulo Linux) ganha, logo depois de
   `OpenSettings`:

   ```rust
   /// `Ctrl+O` no editor: escolher um arquivo e abri-lo em outro processo.
   OpenFile,
   /// Arquivo solto no editor: abri-lo em outro processo.
   OpenPath(PathBuf),
   ```

   Atualize `Armazena:`.
2. `NativeEditorWire` ganha, logo depois de `Settings` (antes de `Close`):

   ```rust
   Open,
   OpenPath {
       path: PathBuf,
   },
   ```

   (com `rename_all = "snake_case"` já existente, viram `"open"` e `"open_path"`). Atualize a doc.
3. `parse_editor_event`: `NativeEditorWire::Open => NativeEditorEvent::OpenFile,` e
   `NativeEditorWire::OpenPath { path } => NativeEditorEvent::OpenPath(path),`. `open_path` sem
   `path` ou com `path` que não é texto → `None` (o `serde` já recusa).
4. `//!`: data do dia; cite os comandos `open` e `open_path`.

## Parte C — `main.rs`

No `match` dos eventos do editor GTK (`AppMessage::NativeEditorEvent`), logo depois de
`native_ui::NativeEditorEvent::OpenSettings => self.open_settings_process(),`:

```rust
native_ui::NativeEditorEvent::OpenFile => {
    Task::perform(image_sources::pick_image_file(), AppMessage::EditorFilePicked)
}
native_ui::NativeEditorEvent::OpenPath(path) => self.open_file_in_new_editor(path),
```

Data do `//!` de `main.rs`.

## Bordas que o teste cobre

- `{"cmd":"open"}` → `OpenFile`; `{"cmd": "open_path", "path": "/img/a b.png"}` →
  `OpenPath`; sem `path` ou `path` numérico → `None`; comandos antigos iguais.
- No script: `Ctrl+O` envia `open` depois do bloco de `Ctrl+S`, uma única vez; o `DropTarget` de
  `Gio.File` envia `open_path` e é anexado à janela, tudo dentro de `build_editor`.

## Verificação

1. `scripts/quality-gate.sh --task app` (o gate só faz `ast.parse` do Python).
2. Roteiro manual da seção 6 de `2d-integracao-desktop.md` (o teste não abre janela).
