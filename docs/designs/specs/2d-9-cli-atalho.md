# Tarefa 2D.9 — `--install-shortcut` seguro e `--uninstall-shortcut` (binário, Linux)

Pré-requisitos: 2D.8 concluída.
Tipo de tarefa: **`app`**.

Teste de aceite (o agente principal copia e commita antes):
`docs/designs/specs/2d-tests/shortcut_setup_acceptance.rs` →
`crates/lx-snippingtool/src/tests/shortcut_setup_acceptance.rs`. **Você** acrescenta no fim do
arquivo novo `shortcut_setup.rs`:

```rust
#[cfg(test)]
#[path = "tests/shortcut_setup_acceptance.rs"]
mod shortcut_setup_acceptance;
```

Arquivos que você pode alterar:
- `crates/lx-snippingtool/src/shortcut_setup.rs` (novo);
- `crates/lx-snippingtool/src/cli.rs`;
- `crates/lx-snippingtool/src/main.rs`.

Não toque em testes existentes, no núcleo, em `tray.rs`, no `.desktop` nem em `Cargo.toml`.
O caminho do Windows (`install_windows_shortcut`, com `unsafe` antigo) **não muda**.

Siga o `AGENTS.md`. Proibido em linhas novas: `.unwrap()`/`.expect()` fora de testes, `unsafe`,
`#[allow(...)]`, `todo!`, `dbg!`.

**Não execute** `--install-shortcut`/`--uninstall-shortcut` no ambiente real durante a tarefa: eles
gravam nas configurações do GNOME do usuário. Os testes não chamam `gsettings`.

## Parte A — `cli.rs`

1. `install_shortcut` passa a ter `#[arg(long, conflicts_with = "uninstall_shortcut")]` (a doc
   continua).
2. Campo novo logo depois dele:

   ```rust
   /// Remove the global shortcut registered by --install-shortcut (GNOME) and exit.
   #[arg(long)]
   pub uninstall_shortcut: bool,
   ```

3. Atualize `Armazena:` e o `//!`.

## Parte B — `shortcut_setup.rs` (novo, só Linux)

```rust
//! Módulo: `shortcut_setup`
//! Objetivos: Executar `--install-shortcut` e `--uninstall-shortcut` no Linux com a lógica de
//! `lx_snip_core::shortcuts`: no GNOME grava ou remove o atalho por `gsettings` sem sobrescrever
//! nada do usuário; no KDE e nos demais ambientes só imprime instruções.
//! Principais itens: `GsettingsCli`, `outcome_message`, `run_install_shortcut` e
//! `run_uninstall_shortcut`.
//! Última alteração: <data do dia>

use std::process::Command;
use lx_snip_core::shortcuts::{
    install_gnome_shortcut, manual_instructions, shortcut_backend, shortcut_command,
    uninstall_gnome_shortcut, GSettings, ShortcutBackend, ShortcutOutcome,
};

pub struct GsettingsCli;                                   // /// Armazena: nada
fn run_gsettings(args: &[&str]) -> Result<String, String>  // ver abaixo
impl GSettings for GsettingsCli { get / set / reset }
pub fn outcome_message(outcome: &ShortcutOutcome) -> (String, i32)
fn current_backend() -> ShortcutBackend
pub fn run_install_shortcut() -> (String, i32)
pub fn run_uninstall_shortcut() -> (String, i32)
```

- `run_gsettings`: `Command::new("gsettings").args(args).output()`; falha ao executar →
  `Err(format!("failed to run gsettings: {e}"))`; status de sucesso → `Ok(stdout aparado)`; senão
  `Err(stderr aparado)` (ambos com `String::from_utf8_lossy`).
- `get` → `run_gsettings(&["get", schema, key])`; `set` → `&["set", schema, key, value]` (o valor
  já vem em texto GVariant do núcleo); `reset` → `&["reset", schema, key]`.
- `outcome_message` (mensagens em inglês, como o resto da saída de terminal):

  | Resultado | Mensagem | Código |
  |---|---|---|
  | `Installed { command }` | `"Registered Ctrl+Shift+S -> {command}\nUndo with: lx-snippingtool --uninstall-shortcut"` | 0 |
  | `AlreadyInstalled { command }` | `"Ctrl+Shift+S is already registered -> {command}"` | 0 |
  | `KeptUserCommand { command }` | `"Kept your customized shortcut -> {command}\nTo replace it, run lx-snippingtool --uninstall-shortcut and then --install-shortcut."` | 0 |
  | `Conflict { owner }` | `"Ctrl+Shift+S is already used by \"{owner}\"; nothing was changed. Free that shortcut or pick another key in Settings > Keyboard."` | 1 |
  | `Removed { command }` | `"Removed the Ctrl+Shift+S shortcut (it ran: {command})"` | 0 |
  | `NotInstalled` | `"No lx-snippingtool shortcut to remove."` | 0 |

- `current_backend`: `shortcut_backend(std::env::var("XDG_CURRENT_DESKTOP").ok().as_deref())`.
- `run_install_shortcut`: `exe = std::env::current_exe()` (erro →
  `("Failed to register shortcut: {err}", 1)`); `command = shortcut_command(&exe.display().to_string())`;
  fora do GNOME → `(manual_instructions(backend, &command), 0)`; no GNOME →
  `install_gnome_shortcut(&mut GsettingsCli, &command)`: `Ok` → `outcome_message`; `Err` →
  `("Failed to register shortcut: {err}", 1)`.
- `run_uninstall_shortcut`: fora do GNOME →
  `("Automatic removal is only available on GNOME; remove the shortcut in your desktop settings.", 0)`;
  no GNOME → `uninstall_gnome_shortcut(&mut GsettingsCli)`: `Ok` → `outcome_message`; `Err` →
  `("Failed to remove shortcut: {err}", 1)`.

## Parte C — `main.rs`

1. Declare o módulo junto dos outros: `#[cfg(target_os = "linux")] mod shortcut_setup;` (logo
   depois de `mod save_dialog;`).
2. **Apague** a função `install_gnome_shortcut` inteira (com a doc).
3. Troque o bloco `if cli.install_shortcut { ... }` de `main()` por:

   ```rust
   #[cfg(target_os = "linux")]
   if cli.install_shortcut || cli.uninstall_shortcut {
       let (message, code) = if cli.uninstall_shortcut {
           shortcut_setup::run_uninstall_shortcut()
       } else {
           shortcut_setup::run_install_shortcut()
       };
       if code == 0 {
           println!("{message}");
           return;
       }
       eprintln!("{message}");
       std::process::exit(code);
   }

   #[cfg(not(target_os = "linux"))]
   if cli.uninstall_shortcut {
       eprintln!("--uninstall-shortcut is not available on this OS yet");
       std::process::exit(1);
   }

   #[cfg(not(target_os = "linux"))]
   if cli.install_shortcut {
       #[cfg(target_os = "windows")]
       let res = install_windows_shortcut();
       #[cfg(not(target_os = "windows"))]
       let res: Result<(), String> = Err("Shortcut registration unsupported on this OS".into());

       if let Err(err) = res {
           eprintln!("Failed to register shortcut: {err}");
           std::process::exit(1);
       }
       return;
   }
   ```

4. Atualize o `//!` de `main.rs` (o módulo `shortcut_setup`).

## Bordas que o teste cobre

- Flags sozinhas e em conflito.
- Mensagem e código de cada resultado (só `Conflict` sai com 1); mensagens citam o comando ou o
  dono e o caminho de desfazer.
- `main.rs` não tem mais `fn install_gnome_shortcut` nem `"custom-keybindings"`, e chama as duas
  funções de `shortcut_setup`; `shortcut_setup.rs` implementa `GSettings` para `GsettingsCli`.

## Verificação

1. `scripts/quality-gate.sh --task app`.
2. Revisor: o teste manual fica com o usuário (seção 6 de `2d-integracao-desktop.md`): com o atalho
   atual dele, `--install-shortcut` deve responder `Kept your customized shortcut -> ...` sem mudar
   nada (`gsettings get ... custom-keybinding:/.../lx-snippingtool/ command` igual antes e depois).
