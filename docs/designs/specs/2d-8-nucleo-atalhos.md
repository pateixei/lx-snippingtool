# Tarefa 2D.8 — Atalho global por capacidade, conflitos e desfazer (`lx-snip-core::shortcuts`)

Pré-requisitos: 2D.7 concluída (ou qualquer commit com a 2C; não depende de 2D.1–2D.7).
Tipo de tarefa: **`core`**.

Teste de aceite (o agente principal copia e commita antes):
`docs/designs/specs/2d-tests/shortcuts_tests.rs` → `crates/lx-snip-core/tests/shortcuts_tests.rs`.

Arquivos que você pode alterar:
- `crates/lx-snip-core/src/shortcuts.rs` (novo);
- `crates/lx-snip-core/src/lib.rs` (`pub mod shortcuts;` depois de `pub mod settings;` e `//!`).

Não toque em testes existentes, no binário nem em `Cargo.toml`. Nenhuma dependência nova. Este
módulo **não executa** `gsettings`: toda leitura e escrita passa pelo trait `GSettings`, que o
binário implementa (2D.9) e o teste simula em memória.

Siga o `AGENTS.md` (`//!` com a data do dia; `///` Input/Output; `///` Armazena; cada item público
documentado). Proibido em linhas novas: `.unwrap()`/`.expect()` fora de testes, `unsafe`,
`#[allow(...)]`, `todo!`, `dbg!`; nenhuma função com mais de 7 parâmetros.

## Contexto

Hoje `--install-shortcut` (em `main.rs`) grava às cegas o atalho personalizado do GNOME
`/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/lx-snippingtool/`, trocando o
comando que o usuário tenha personalizado e sem olhar se `Ctrl+Shift+S` já está em uso. O usuário
deste projeto tem esse atalho apontando para
`~/.local/bin/lx-snippingtool --mode rect --timing live --quick`: **isso não pode ser
sobrescrito**.

## Parte A — constantes

```rust
pub const MEDIA_KEYS_SCHEMA: &str = "org.gnome.settings-daemon.plugins.media-keys";
pub const CUSTOM_LIST_KEY: &str = "custom-keybindings";
pub const CUSTOM_SCHEMA: &str = "org.gnome.settings-daemon.plugins.media-keys.custom-keybinding";
pub const SHORTCUT_PATH: &str =
    "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/lx-snippingtool/";
pub const SHORTCUT_NAME: &str = "LX Snipping Tool";
pub const DEFAULT_BINDING: &str = "<Control><Shift>s";
pub const SHORTCUT_ARGS: [&str; 2] = ["--mode", "rect"];
/// Atalhos do GNOME Shell conferidos contra conflito (esquema, chave); valores do tipo `as`.
pub const BUILTIN_BINDING_KEYS: [(&str, &str); 4] = [
    ("org.gnome.shell.keybindings", "show-screenshot-ui"),
    ("org.gnome.shell.keybindings", "screenshot"),
    ("org.gnome.shell.keybindings", "screenshot-window"),
    ("org.gnome.shell.keybindings", "show-screen-recording-ui"),
];
```

## Parte B — tipos

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutBackend { Gnome, Kde, Manual }

/// Valores sempre em texto GVariant (ex.: "['a']", "'x'", "@as []").
/// Esquema realocável: "<CUSTOM_SCHEMA>:<caminho>".
pub trait GSettings {
    fn get(&mut self, schema: &str, key: &str) -> Result<String, String>;
    fn set(&mut self, schema: &str, key: &str, value: &str) -> Result<(), String>;
    fn reset(&mut self, schema: &str, key: &str) -> Result<(), String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShortcutOutcome {
    Installed { command: String },
    AlreadyInstalled { command: String },
    KeptUserCommand { command: String },
    Conflict { owner: String },
    Removed { command: String },
    NotInstalled,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ShortcutError {
    #[error("gsettings failed: {0}")]
    GSettings(String),
    #[error("could not parse the custom shortcut list: {0}")]
    Unparsable(String),
}
```

Documente cada método do trait (com `Input:`/`Output:`) e cada campo das variantes.

## Parte C — funções puras

1. `pub fn shortcut_backend(current_desktop: Option<&str>) -> ShortcutBackend`: divide por `:`,
   apara e compara sem diferenciar maiúsculas; algum item `GNOME` → `Gnome`; senão algum `KDE` →
   `Kde`; senão (e com `None`) → `Manual`. `"GNOME-Flashback:Unity"` é `Manual` (comparação
   exata do item).
2. `pub fn manual_instructions(backend: ShortcutBackend, command: &str) -> String`: texto em
   inglês (saída de terminal) que **contém o comando e `Ctrl+Shift+S`**:
   - `Kde`: `"KDE Plasma: open System Settings > Keyboard > Shortcuts, choose \"Add New\" > \"Command or Script\", enter the command\n  {command}\nand assign Ctrl+Shift+S."`
   - `Gnome`: `"GNOME: open Settings > Keyboard > View and Customize Shortcuts > Custom Shortcuts, add the command\n  {command}\nand assign Ctrl+Shift+S."`
   - `Manual`: `"Automatic registration is not available on this desktop. Create a global shortcut in your desktop settings that runs\n  {command}\nfor example with Ctrl+Shift+S."`
3. `pub fn parse_strv(text: &str) -> Option<Vec<String>>`: apara; tira o prefixo opcional `@as`
   e apara de novo; precisa começar com `[` e terminar com `]`; dentro, zero ou mais strings entre
   aspas simples **ou** duplas, separadas por `,` com espaços opcionais; `\` escapa o próximo
   caractere (o caractere entra sem a barra). Vírgula sobrando, falta de vírgula, item sem aspas
   ou lixo depois do `]` → `None`. `"@as []"` e `"[]"` → `Some(vec![])`.
4. `pub fn format_string(value: &str) -> String`: `'` + valor com `\` → `\\` e `'` → `\'` + `'`.
5. `pub fn format_strv(items: &[String]) -> String`: vazia → `"@as []"`; senão
   `"[" + itens em format_string unidos por ", " + "]"`.
6. `pub fn parse_string(text: &str) -> Option<String>`: apara; uma única string entre aspas
   (simples ou duplas, com `\` como escape); sobra depois da aspa final → `None`.
7. `pub fn normalize_binding(binding: &str) -> Option<String>`: apara; vazio ou `disabled` (sem
   diferenciar maiúsculas) → `None`. Lê prefixos `<...>`: `control`/`ctrl`/`primary` → Control,
   `alt`, `shift`, `super` (sem diferenciar maiúsculas); outro nome → `None`. O resto é a tecla;
   vazia → `None`. Saída: os modificadores presentes na ordem `<Control><Alt><Shift><Super>` e a
   tecla em minúsculas. Ex.: `"<Shift><Control>S"` → `"<Control><Shift>s"`,
   `"<Super><Alt>Print"` → `"<Alt><Super>print"`.
8. `pub fn shortcut_command(exe: &str) -> String`: `exe` (entre aspas simples se tiver espaço) +
   `" "` + `SHORTCUT_ARGS.join(" ")`. Ex.: `"/x/lx --mode rect"`, `"'/my apps/lx' --mode rect"`.

## Parte D — instalar e remover (pelo trait)

Auxiliares privadas sugeridas: `custom_schema(path) -> String` (`"{CUSTOM_SCHEMA}:{path}"`);
`read_list(gs) -> Result<Vec<String>, ShortcutError>` (erro de `get` → `GSettings(msg)`; texto que
`parse_strv` recusa → `Unparsable(texto lido)`); `read_custom(gs, path, key) -> String` (`get` +
`parse_string`; qualquer falha → `""`); `find_conflict(gs, &list) -> Option<String>`.

`find_conflict`: compara `normalize_binding` de cada binding com `normalize_binding(DEFAULT_BINDING)`:
1. para cada caminho da lista **diferente** de `SHORTCUT_PATH`, lê `binding`; se coincide, o dono
   é o `name` do atalho, ou o próprio caminho quando o nome é vazio;
2. depois, para cada `(schema, key)` de `BUILTIN_BINDING_KEYS`: `get` que falha é ignorado
   (esquema inexistente em GNOME antigo); valor lido com `parse_strv` (falha → lista vazia); se
   algum item coincide, o dono é `"<schema> <key>"`.

```rust
pub fn install_gnome_shortcut(gs: &mut dyn GSettings, command: &str)
    -> Result<ShortcutOutcome, ShortcutError>
```
1. `list = read_list(gs)?`;
2. se `SHORTCUT_PATH` está na lista: lê `command` do atalho; igual ao pedido →
   `AlreadyInstalled { command }`; diferente → `KeptUserCommand { command: <o existente> }`.
   **Nenhuma escrita.**
3. senão, `find_conflict` com dono → `Conflict { owner }`. **Nenhuma escrita.**
4. senão grava, nesta ordem, com `set` e valores em `format_string`: `name` = `SHORTCUT_NAME`,
   `command` = `command`, `binding` = `DEFAULT_BINDING` (esquema `custom_schema(SHORTCUT_PATH)`);
   **por último** grava a lista (`MEDIA_KEYS_SCHEMA`, `CUSTOM_LIST_KEY`) com `SHORTCUT_PATH`
   acrescentado no fim, em `format_strv`. Erro de `set` → `GSettings(msg)` (a lista só muda se
   tudo antes deu certo). Devolve `Installed { command }`.

```rust
pub fn uninstall_gnome_shortcut(gs: &mut dyn GSettings) -> Result<ShortcutOutcome, ShortcutError>
```
1. `list = read_list(gs)?`; sem `SHORTCUT_PATH` → `NotInstalled`, **nenhuma escrita**;
2. lê o `command` atual (para informar);
3. grava a lista sem `SHORTCUT_PATH` (demais na mesma ordem; vazia vira `"@as []"`);
4. `reset` de `name`, `command` e `binding` do atalho;
5. devolve `Removed { command }`.

Isso desfaz exatamente uma instalação (a lista volta ao que era) e também remove a entrada
personalizada pelo usuário quando ele pede `--uninstall-shortcut` (o comando antigo é informado).

`//!`: Módulo `shortcuts`; Objetivos "Decidir, sem E/S direta, como registrar o atalho global por
ambiente (GNOME por `gsettings`, instruções para KDE e demais), detectar conflitos, nunca
sobrescrever o comando personalizado e permitir desfazer"; Principais itens: todos os públicos.

## Bordas que o teste cobre

- `ubuntu:GNOME` → `Gnome`; `KDE` → `Kde`; `sway`/vazio/`None`/`GNOME-Flashback:Unity` → `Manual`.
- GVariant: listas com aspas mistas e escape, inválidas → `None`; ida e volta.
- Normalização: ordem, `<Primary>`, `<Ctrl>`, maiúsculas, `disabled`, modificador desconhecido.
- Instalação nova preserva o atalho alheio, grava a lista por último; desfazer restaura a lista e
  apaga as três chaves; lista vazia volta a `"@as []"`.
- Mesmo comando → `AlreadyInstalled`; comando personalizado → `KeptUserCommand` sem escrita.
- Conflito com outro atalho personalizado (por nome ou caminho) e com o GNOME Shell, sem escrita;
  `<Shift><Control>Escape`, `Print` e `<Shift>Print` não conflitam.
- Erros: chave ausente, lista ilegível (`Unparsable("oops")`), `set` que falha sem mudar a lista.

## Verificação

1. `scripts/quality-gate.sh --task core`.
