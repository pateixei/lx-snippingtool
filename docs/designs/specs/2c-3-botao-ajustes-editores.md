# Tarefa 2C.3 — botão "Ajustes" nos dois editores (GTK e Iced) e ligação em `main.rs`

> **Delegação:** interface com janela real (AGENTS.md §5). O Qwen implementa; o revisor faz o
> roteiro manual do fim e confere hunk a hunk os dois arquivos sensíveis.

Pré-requisitos: 2C.1 e 2C.2 concluídas e commitadas (`settings_command_args` no núcleo; o binário
aceita `--home --settings [--private]` e abre a tela inicial já nos Ajustes).
Tipo de tarefa: `app`.

Testes de aceite (o agente principal copia e commita antes de começar):
- `docs/designs/specs/2c-tests/editor_settings_acceptance.rs` →
  `crates/lx-snippingtool/src/tests/editor_settings_acceptance.rs`;
- `docs/designs/specs/2c-tests/native_settings_acceptance.rs` →
  `crates/lx-snippingtool/src/tests/native_settings_acceptance.rs`.

Arquivos que você pode alterar, e só estes:
- `crates/lx-snippingtool/src/editor.rs` — **só os hunks E1–E8 abaixo**;
- `crates/lx-snippingtool/src/native_ui_gtk.py` — **só os hunks G1–G3 abaixo**;
- `crates/lx-snippingtool/src/native_ui.rs`;
- `crates/lx-snippingtool/src/icons.rs`;
- `crates/lx-snippingtool/src/main.rs`.

> **Por que tão restrito:** `editor.rs` e `native_ui_gtk.py` têm um trabalho grande de zoom não
> commitado do usuário em outro checkout. Cada linha a mais nesses dois arquivos é um possível
> conflito de merge. Não reformate, não reordene, não "aproveite para melhorar" nada neles: nem o
> comentário `// Top Unified HeaderBar ...` (linha 651), nem o `//! Principais itens` (linha 3),
> nem o comentário `# Option D Unified HeaderBar ...` do Python. Os números de linha abaixo são do
> arquivo no commit da 2C.2 (idêntico ao `03e2bf0` nesses dois arquivos); use as âncoras de texto
> para confirmar a posição.

Siga o `AGENTS.md`:
- `//!` na linha 1 de todo `.rs` alterado, com `Última alteração: 2026-12-21`;
- `///` com `Input:`/`Output:` em toda função;
- `///` com `Armazena:` em todo tipo.

Proibido em linhas novas: `.unwrap()`/`.expect()` fora de testes, `unsafe`, `#[allow(...)]`,
`todo!`, `dbg!`. Nenhuma função com mais de 7 parâmetros.

## Desenho (resumo, para você não reinventar)

O botão "Ajustes" do editor **não** troca a fase do `AppCore` (isso fecharia o editor e perderia a
imagem). Ele abre os Ajustes em **outro processo** do mesmo executável, com
`settings_command_args(self.private)` (= `--home --settings [--private]`), pelo mesmo
`spawn_capture` que a tela inicial já usa para disparar capturas. O editor continua aberto e
recebendo eventos. Se o processo filho não puder ser criado, o editor mostra uma mensagem na barra
de status e nada mais muda.

## Parte A — `icons.rs`

Depois de `ICON_HISTORY`, acrescente (o SVG precisa ser exatamente este, para ficar igual ao do
GTK):

```rust
/// Ícone de engrenagem do botão "Ajustes" do editor.
pub const ICON_SETTINGS: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4"><circle cx="8" cy="8" r="4.2"/><circle cx="8" cy="8" r="1.7"/><path stroke-width="2.2" d="M8 1.6v2.2M8 12.2v2.2M1.6 8h2.2M12.2 8h2.2M3.5 3.5l1.55 1.55M10.95 10.95l1.55 1.55M12.5 3.5l-1.55 1.55M5.05 10.95L3.5 12.5"/></svg>"#;
```

Atualize a data do `//!` para `2026-12-21`.

## Parte B — `editor.rs` (editor Iced): exatamente 8 hunks

| Hunk | Onde | O quê |
|---|---|---|
| E1 | linha 4 (`//! Última alteração: 2026-11-20`) | trocar a data por `2026-12-21`. Mais nada no cabeçalho. |
| E2 | linha 118 (`/// Armazena:` de `EditorMessage`) | trocar `exportação, histórico, tema` por `exportação, histórico, ajustes, tema`. |
| E3 | **inserir** depois da linha 156 (`    SaveCompleted(Result<Option<PathBuf>, String>),`) e antes da linha 157 (`    /// Trigger a new capture from the editor.`) | as 2 linhas do bloco E3 abaixo. |
| E4 | linha 166 (`/// Armazena:` de `EditorAction`) | trocar `` `NewCapture` e `OpenHistory` `` por `` `NewCapture`, `OpenHistory` e `OpenSettings` ``. |
| E5 | **inserir** depois da linha 188 (`    },` que fecha `PickCustomColor`) e antes da linha 189 (`    /// Start a new screen capture.`) | as 2 linhas do bloco E5. |
| E6 | **inserir** depois da linha 635 (`            }` que fecha o braço `EditorMessage::OpenHistory`) e antes da linha 636 (`            EditorMessage::ToggleTheme => {`) | as 4 linhas do bloco E6. |
| E7 | **inserir** depois da linha 675 (linha em branco logo após `        .on_press(EditorMessage::OpenHistory);`) e antes da linha 676 (`        let mut undo_btn = ...`) | o bloco E7 (12 linhas + 1 em branco). |
| E8 | linhas 690–692 (`let mut left_header = row![new_btn, history_btn, v_divider(p), undo_btn, redo_btn]` + `.spacing(6)` + `.align_y(...)`) | substituir pelo bloco E8 (é a saída do `rustfmt`). |

Bloco E3 (variante de `EditorMessage`; fica **antes** de `NewCapture` de propósito, longe do fim
do enum onde o zoom insere variantes):

```rust
    /// Open the Settings window (another process) from the editor.
    OpenSettings,
```

Bloco E5 (variante de `EditorAction`; também antes de `NewCapture`):

```rust
    /// Open the Settings window in another process, keeping this editor open.
    OpenSettings,
```

Bloco E6 (braço de `EditorState::update`, mesmo padrão de `NewCapture`/`OpenHistory`):

```rust
            EditorMessage::OpenSettings => {
                self.commit_curve_waypoints();
                Some(EditorAction::OpenSettings)
            }
```

Bloco E7 (botão, mesmo estilo de `history_btn`; o Iced não usa dicas nos botões irmãos, então
não acrescente `tooltip` aqui):

```rust
        let settings_btn = button(
            row![
                icons::icon(icons::ICON_SETTINGS, 14.0, p.text),
                text("Ajustes").size(13).color(p.text),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([6, 12])
        .style(win11_card_btn(p))
        .on_press(EditorMessage::OpenSettings);

```

Bloco E8:

```rust
        let mut left_header = row![
            new_btn,
            history_btn,
            settings_btn,
            v_divider(p),
            undo_btn,
            redo_btn
        ]
        .spacing(6)
        .align_y(Alignment::Center);
```

Resultado visual: `New | History | Ajustes | ┆ | ↶ ↷ [Reset Crop]` à esquerda; tema, Save e Copy
à direita sem mudança. Não acrescente testes em `editor.rs` (o teste de aceite entra por
`main.rs`, Parte E.6).

## Parte C — `native_ui_gtk.py` (editor GTK/Libadwaita): exatamente 3 hunks

O gate só valida o Python com `ast.parse` (Layer 2: erro de sintaxe reprova). Quem confere o
conteúdo é o teste de aceite `native_settings_acceptance.rs`, que procura os trechos abaixo,
**literalmente**, em `NATIVE_GTK_SCRIPT`. Escreva-os exatamente assim (aspas duplas, espaços,
`{"cmd": "settings"}` com espaço depois dos dois-pontos).

| Hunk | Onde | O quê |
|---|---|---|
| G1 | **inserir** depois da linha 104 (`    "history": '<svg ...`) e antes da linha 105 (`    "undo": '<svg ...`), dentro de `TOOL_SVG_TEMPLATES` | a linha G1. |
| G2 | **inserir** depois da linha 970 (`    history_btn.connect("clicked", lambda _b: trigger_host_cmd({"cmd": "history"}))`) e antes da linha 971 (em branco) | uma linha em branco + as 3 linhas G2. |
| G3 | **inserir** depois da linha 990 (`    header.pack_start(history_btn)`) e antes da linha 991 (`    header.pack_start(undo_redo_group)`) | a linha G3. |

Linha G1 (mesmo SVG de `ICON_SETTINGS`, com `{color}` no lugar de `currentColor`, porque
`make_svg_texture` usa `str.format(color=...)` e a troca de tema recolore os ícones registrados em
`svg_images`):

```python
    "settings": '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="{color}" stroke-width="1.4"><circle cx="8" cy="8" r="4.2"/><circle cx="8" cy="8" r="1.7"/><path stroke-width="2.2" d="M8 1.6v2.2M8 12.2v2.2M1.6 8h2.2M12.2 8h2.2M3.5 3.5l1.55 1.55M10.95 10.95l1.55 1.55M12.5 3.5l-1.55 1.55M5.05 10.95L3.5 12.5"/></svg>',
```

Linhas G2 (precedidas de uma linha em branco):

```python
    settings_btn, _, _ = make_icon_text_btn("settings", "Ajustes")
    settings_btn.set_tooltip_text("Abrir os Ajustes em outra janela")
    settings_btn.connect("clicked", lambda _b: trigger_host_cmd({"cmd": "settings"}))
```

Linha G3:

```python
    header.pack_start(settings_btn)
```

`trigger_host_cmd` já confirma a curva em andamento (`commit_curve_waypoints`) antes de emitir o
JSON, como New e History. Nada mais muda no Python (o editor **não** se fecha ao clicar).

## Parte D — `native_ui.rs`

1. `NativeEditorEvent`: depois de `OpenHistory`, acrescente

   ```rust
   /// Abre os Ajustes em outro processo, mantendo o editor aberto.
   OpenSettings,
   ```

   e atualize o `Armazena:` (`..., NewCapture, OpenHistory, OpenSettings e Closed`).
2. `NativeEditorWire` (em `linux_native`): depois de `History,` acrescente `Settings,`
   (`rename_all = "snake_case"` faz `{"cmd":"settings"}` casar). Atualize o `Armazena:`.
3. `parse_editor_event`: acrescente
   `NativeEditorWire::Settings => NativeEditorEvent::OpenSettings,` depois do braço de `History`.
4. `//!`: data `2026-12-21`.
5. No fim do arquivo (depois de `pub use non_linux_native::*;` e do `mod tests` Linux):

   ```rust
   #[cfg(all(test, target_os = "linux"))]
   #[path = "tests/native_settings_acceptance.rs"]
   mod native_settings_acceptance;
   ```

   O teste usa `super::{parse_editor_event, NativeEditorEvent, NATIVE_GTK_SCRIPT}`; não mude a
   visibilidade de nada (um submódulo enxerga os itens privados do pai).

## Parte E — `main.rs`

1. Import: `use lx_snip_core::launch::{plan_launch, settings_command_args, LaunchIntent};`.
2. Método novo em `impl AppCore`, logo depois de `open_history_window`:

   ```rust
   /// Abre os Ajustes em outro processo deste executável, sem fechar o editor atual.
   /// Input: `&mut self` | Output: `Task::none()`; se o processo filho não puder ser criado, o
   /// erro vai para o log e para a barra de status do editor (Iced e GTK).
   fn open_settings_process(&mut self) -> Task<AppMessage> {
       if let Err(err) = spawn_capture(&settings_command_args(self.private)) {
           warn!(error = %err, "não foi possível abrir os Ajustes");
           if let AppPhase::Editor(editor) = &mut self.phase {
               editor.status_text = Some(format!("Não foi possível abrir os Ajustes: {err}"));
               if let Some(handle) = &self.native_editor {
                   handle.sync_scene(&editor.scene, editor.status_text.as_deref());
               }
           }
       }
       Task::none()
   }
   ```

   Não feche janelas, não mude `self.phase`, não pegue `capture_lock`.
3. Método novo, logo depois do anterior:

   ```rust
   /// Relê `config.toml` antes de salvar, para que Ajustes gravados em outra janela valham já.
   /// Input: `&mut self` | Output: a configuração saneada e relida (guardada em `self.config`), ou
   /// a configuração já carregada quando a leitura falha (com aviso no log).
   fn config_for_save(&mut self) -> AppConfig {
       match load_or_default() {
           Ok(fresh) => self.config = fresh.sanitized(),
           Err(err) => warn!(
               error = %err,
               "config.toml ilegível; salvando com as preferências carregadas"
           ),
       }
       self.config.clone()
   }
   ```

   Nos **dois** pontos que chamam `save_dialog::save_with_preferences` (o braço
   `Some(EditorAction::RunSaveAs { .. })` do editor Iced e o braço
   `native_ui::NativeEditorEvent::Save` do GTK), troque `let config = self.config.clone();` por
   `let config = self.config_for_save();`. Não mude mais nada nesses braços. `self.private`,
   `self.mode` e o atraso **não** são relidos (privacidade e captura continuam as do lançamento).
4. No `match action` do editor Iced (`AppMessage::Editor`), depois de
   `Some(EditorAction::OpenHistory) => self.open_history_window(),`, acrescente
   `Some(EditorAction::OpenSettings) => self.open_settings_process(),`.
5. No `match ev` de `AppMessage::NativeEditorEvent(Some(ev))`, antes de
   `native_ui::NativeEditorEvent::Closed => {`, acrescente
   `native_ui::NativeEditorEvent::OpenSettings => self.open_settings_process(),`.
   **Não** mexa em `rearm`: ele continua `true`, e o editor GTK continua sendo escutado.
6. No fim do arquivo, depois do `mod tests { ... }` existente:

   ```rust
   #[cfg(test)]
   #[path = "tests/editor_settings_acceptance.rs"]
   mod editor_settings_acceptance;
   ```

7. Doc de `spawn_capture`: a primeira linha vira "Inicia outro processo deste mesmo executável
   (captura disparada pela tela inicial ou Ajustes abertos pelo editor)." e o `Input:` cita
   `capture_command_args` ou `settings_command_args`. Não renomeie a função.
8. `//!` de `main.rs`: em `Principais itens`, acrescente `open_settings_process`. Data
   `2026-12-21`.

## Verificação

1. `scripts/quality-gate.sh --task app`.
2. Revisor, antes de aceitar: `git diff -U0 -- crates/lx-snippingtool/src/editor.rs` deve mostrar
   **exatamente** 8 hunks nas posições E1–E8, e o de `native_ui_gtk.py`, exatamente 3 (G1–G3).
   Qualquer outro hunk nesses arquivos é motivo de recusa.
3. Teste de merge sem tocar no outro checkout (só leitura):

   ```bash
   M=$(mktemp -d)
   for f in editor.rs native_ui_gtk.py; do
     git show 03e2bf0:crates/lx-snippingtool/src/$f > $M/base
     cp /home/paulo/projects/lx-snippingtool/crates/lx-snippingtool/src/$f $M/theirs
     git merge-file -p $M/theirs $M/base crates/lx-snippingtool/src/$f > /dev/null
     echo "$f: $? conflito(s)"
   done
   ```

   Esperado: `native_ui_gtk.py: 0` e `editor.rs: 1` — o único conflito é o cabeçalho `//!`
   (linhas 2–4), porque o zoom também mudou `Objetivos`, `Principais itens` e a data. Resolução:
   ficar com o texto do zoom e a data mais recente.
4. Roteiro manual (GNOME Wayland, editor GTK):
   1. `cargo run -- --editor <algum.png>`; o cabeçalho mostra `New | History | Ajustes | ↶ ↷`,
      engrenagem com a cor do tema; dica "Abrir os Ajustes em outra janela".
   2. Desenhe um traço e comece uma curva (sem terminar). Clique em "Ajustes": abre uma janela
      nova já no painel de Ajustes; o editor continua aberto, com o traço e a curva confirmada.
   3. Alterne o tema do editor (lua/sol): a engrenagem recolore como os outros ícones.
   4. Nos Ajustes, troque o formato para JPEG e o padrão de nome; "Salvar"; feche a janela. No
      editor, "Save": o diálogo propõe o nome novo com extensão `.jpg`.
   5. Clique em "Ajustes" duas vezes seguidas: abrem duas janelas (limitação conhecida, ver
      resumo). Feche-as; o editor segue funcionando (Copy, Undo, Save).
   6. Inicie com `--private` (`cargo run -- --private --editor <png>`), "Ajustes", "Voltar": a tela
      inicial não mostra recentes.
5. Roteiro manual (editor Iced): `XDG_CURRENT_DESKTOP=KDE cargo run -- --editor <algum.png>`
   (força o editor Iced); repita 1, 2 e 4. O botão "Ajustes" fica entre History e o divisor.
6. Não altere os testes de aceite. Se um teste antigo quebrar, pare e escale.
