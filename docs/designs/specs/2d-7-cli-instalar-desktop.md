# Tarefa 2D.7 — `--install-desktop`/`--uninstall-desktop`, ícone próprio e pacotes

Pré-requisitos: 2D.6 concluída.
Tipo de tarefa: **`app`**.

Teste de aceite (o agente principal copia e commita antes):
`docs/designs/specs/2d-tests/desktop_install_acceptance.rs` →
`crates/lx-snippingtool/src/tests/desktop_install_acceptance.rs`. **Você** acrescenta no fim de
`main.rs`:

```rust
#[cfg(test)]
#[path = "tests/desktop_install_acceptance.rs"]
mod desktop_install_acceptance;
```

Arquivos que você pode alterar:
- `crates/lx-snippingtool/src/cli.rs`;
- `crates/lx-snippingtool/src/main.rs`;
- `crates/lx-snippingtool/Cargo.toml` (só os `assets` de DEB e RPM);
- `packaging/io.github.lx_snippingtool.SnippingTool.desktop`.

Não toque em testes existentes, no núcleo, no `.svg` (ele já existe em
`packaging/io.github.lx_snippingtool.SnippingTool.svg`) nem nas dependências.

Siga o `AGENTS.md`. Proibido em linhas novas: `.unwrap()`/`.expect()` fora de testes, `unsafe`,
`#[allow(...)]`, `todo!`, `dbg!`.

## Parte A — `cli.rs`

Dois campos novos, logo antes de `hold_clipboard`:

```rust
/// Install the launcher (.desktop with "Open With" for PNG/JPEG) and icon for this user, then exit.
#[arg(long, conflicts_with = "uninstall_desktop")]
pub install_desktop: bool,

/// Remove the launcher and icon installed by --install-desktop, then exit.
#[arg(long)]
pub uninstall_desktop: bool,
```

Não entram em `launch_args` (são comandos que saem logo). Atualize `Armazena:` e o `//!`.

## Parte B — `main.rs`

1. Constante e função novas, logo antes de `install_windows_shortcut` (ou do primeiro item depois
   de `install_gnome_shortcut`):

   ```rust
   /// Ícone próprio do aplicativo, instalado por `--install-desktop`.
   #[cfg(target_os = "linux")]
   const ICON_SVG: &[u8] =
       include_bytes!("../../../packaging/io.github.lx_snippingtool.SnippingTool.svg");

   /// Instala ou remove o lançador `.desktop` e o ícone do usuário.
   /// Input: `uninstall` | Output: linhas a imprimir no terminal, ou a mensagem de erro.
   #[cfg(target_os = "linux")]
   fn run_desktop_command(uninstall: bool) -> Result<Vec<String>, String>
   ```

   Comportamento de `run_desktop_command`:
   - `data_home = user_data_home(|name| std::env::var(name).ok())`; `None` →
     `Err("neither XDG_DATA_HOME nor HOME is set")`;
   - instalar: `exe = std::env::current_exe()`; `install_desktop_files(&data_home, &exe,
     ICON_SVG)`; linhas: `"Installed <desktop_file>"`; `"Installed <icon_file>"` ou, com
     `icon_written == false`, `"Kept existing icon <icon_file>"`; por fim
     `"Undo with: lx-snippingtool --uninstall-desktop"`;
   - remover: `uninstall_desktop_files(&data_home, ICON_SVG)`; uma linha
     `"Removed <caminho>"` por item de `removed`, uma
     `"Kept <caminho> (not created by lx-snippingtool)"` por item de `kept`; nenhuma das duas →
     `"Nothing to remove."`;
   - erros do núcleo viram `Err(err.to_string())`;
   - depois de instalar ou remover com sucesso, rode, ignorando qualquer falha (o programa pode
     não existir):
     `Command::new("update-desktop-database").arg(data_home.join("applications"))` com
     `stdout`/`stderr` em `Stdio::null()` e `.status()`; o resultado é descartado com `let _ =`.
   Caminhos são impressos com `.display()`.
2. Em `main()`, **antes** do bloco `if cli.install_shortcut {`:

   ```rust
   if cli.install_desktop || cli.uninstall_desktop {
       #[cfg(target_os = "linux")]
       let res = run_desktop_command(cli.uninstall_desktop);
       #[cfg(not(target_os = "linux"))]
       let res: Result<Vec<String>, String> =
           Err("--install-desktop is only available on Linux".to_string());
       match res {
           Ok(lines) => {
               for line in lines {
                   println!("{line}");
               }
               return;
           }
           Err(err) => {
               eprintln!("{err}");
               std::process::exit(1);
           }
       }
   }
   ```

3. `//!` de `main.rs`: cite `run_desktop_command` e `ICON_SVG`.

## Parte C — `.desktop` do pacote

Substitua **todo** o conteúdo de `packaging/io.github.lx_snippingtool.SnippingTool.desktop` pelo
texto da Parte C da `2d-6-nucleo-desktop.md` (o mesmo que
`lx_snip_core::desktop::render_desktop_entry("lx-snippingtool", false)` gera, byte a byte,
terminando em `\n`). Muda: `Name[pt_BR]`, `GenericName[pt_BR]`, `Comment[pt_BR]`,
`Keywords[pt_BR]`, `Icon=io.github.lx_snippingtool.SnippingTool` e os `Name[pt_BR]` das ações.

## Parte D — `Cargo.toml` (pacotes)

Acrescente o ícone aos dois `assets`, logo depois da linha do `.desktop` em cada lista:

```toml
    ["../../packaging/io.github.lx_snippingtool.SnippingTool.svg", "usr/share/icons/hicolor/scalable/apps/io.github.lx_snippingtool.SnippingTool.svg", "644"],
```

```toml
    { source = "../../packaging/io.github.lx_snippingtool.SnippingTool.svg", dest = "/usr/share/icons/hicolor/scalable/apps/io.github.lx_snippingtool.SnippingTool.svg", mode = "644" },
```

Nada mais em `Cargo.toml` (`Cargo.lock` não muda).

## Bordas que o teste cobre

- Flags aceitas sozinhas e em conflito entre si.
- `.desktop` do pacote == `render_desktop_entry("lx-snippingtool", false)` e com `Icon=<APP_ID>`.
- `ICON_SVG` == `.svg` do repositório (Linux).
- DEB e RPM instalam o ícone.

## Verificação

1. `scripts/quality-gate.sh --task app`.
2. Teste sem tocar no ambiente real:
   `XDG_DATA_HOME=$(mktemp -d) target/debug/lx-snippingtool --install-desktop`, conferir os dois
   arquivos, rodar `desktop-file-validate` no `.desktop` gerado e
   `XDG_DATA_HOME=<mesmo dir> target/debug/lx-snippingtool --uninstall-desktop`.
