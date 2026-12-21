# Tarefa 2D.6 — Instalação reversível do `.desktop` e do ícone (`lx-snip-core::desktop`)

Pré-requisitos: 2D.5 concluída.
Tipo de tarefa: **`core`**.

Teste de aceite (o agente principal copia e commita antes):
`docs/designs/specs/2d-tests/desktop_tests.rs` → `crates/lx-snip-core/tests/desktop_tests.rs`.

Arquivos que você pode alterar:
- `crates/lx-snip-core/src/desktop.rs` (novo);
- `crates/lx-snip-core/src/lib.rs` (`pub mod desktop;` depois de `pub mod delivery;` e `//!`).

Não toque em testes existentes, no binário, em `packaging/` nem em `Cargo.toml`. Nenhuma
dependência nova.

Siga o `AGENTS.md` (`//!` com a data do dia; `///` Input/Output; `///` Armazena; cada variante e
constante documentada). Proibido em linhas novas: `.unwrap()`/`.expect()` fora de testes,
`unsafe`, `#[allow(...)]`, `todo!`, `dbg!`.

Princípio: **nada é automático e tudo é reversível**. O binário só chama estas funções com
`--install-desktop`/`--uninstall-desktop` (2D.7). Nunca sobrescreva nem apague um arquivo que o app
não criou.

## Parte A — constantes e tipos

```rust
pub const APP_ID: &str = "io.github.lx_snippingtool.SnippingTool";
/// Só o que `import::decode_image` decodifica.
pub const DESKTOP_MIME_TYPES: [&str; 2] = ["image/png", "image/jpeg"];
pub const INSTALL_MARKER: &str = "X-LxSnippingTool-Installed=true";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopPaths { pub desktop_file: PathBuf, pub icon_file: PathBuf }

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DesktopError {
    #[error("unsupported executable path for a .desktop entry: {0}")]
    UnsupportedExePath(String),
    #[error("{0} already exists and was not created by lx-snippingtool; nothing was changed")]
    NotOurs(PathBuf),
    #[error("{0}")]
    Io(String),                  // "<caminho>: <motivo>"
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallReport { pub paths: DesktopPaths, pub icon_written: bool }

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UninstallReport { pub removed: Vec<PathBuf>, pub kept: Vec<PathBuf> }
```

Nota: o `thiserror` 2 formata `{0}` de um `PathBuf` com `.display()` sozinho; escreva como acima.

## Parte B — funções puras

```rust
/// XDG_DATA_HOME (aparado) quando é caminho absoluto; senão HOME (aparado, absoluto) + ".local/share";
/// senão None. Relativo ou vazio é ignorado.
pub fn user_data_home(get: impl Fn(&str) -> Option<String>) -> Option<PathBuf>

/// desktop_file = data_home/applications/<APP_ID>.desktop
/// icon_file    = data_home/icons/hicolor/scalable/apps/<APP_ID>.svg
pub fn desktop_paths(data_home: &Path) -> DesktopPaths

/// Caminho do executável como primeiro argumento do Exec. Erro `UnsupportedExePath` se: não for
/// UTF-8, estiver vazio, ou contiver `"` `` ` `` `$` `\` `%` `'` `\n` `\r` `\t`. Com espaço (e sem os
/// proibidos): entre aspas duplas. Senão: como está.
pub fn desktop_exec_arg(exe: &Path) -> Result<String, DesktopError>

/// Texto do .desktop (ver Parte C). `installed = true` acrescenta INSTALL_MARKER ao grupo principal.
pub fn render_desktop_entry(exec: &str, installed: bool) -> String

/// true quando alguma linha, aparada, é exatamente INSTALL_MARKER.
pub fn is_installed_by_us(contents: &str) -> bool
```

## Parte C — texto exato de `render_desktop_entry("lx-snippingtool", false)`

Para outro `exec`, troque cada `lx-snippingtool` que vem logo depois de `Exec=` pelo valor de
`exec` (são quatro: `Exec` principal e o de cada ação). O `MimeType` é montado de
`DESKTOP_MIME_TYPES` (cada item seguido de `;`). Com `installed = true`, a linha
`X-LxSnippingTool-Installed=true` entra logo depois de `Actions=...` (antes da linha em branco).
O arquivo termina com `\n` depois do último `Exec`.

```ini
[Desktop Entry]
Type=Application
Name=Snipping Tool
Name[pt_BR]=Ferramenta de Captura
GenericName=Screen Capture & Annotation
GenericName[pt_BR]=Captura e anotação de tela
Comment=Capture, annotate, and redact screen snips
Comment[pt_BR]=Capture, anote e oculte partes da tela
Exec=lx-snippingtool --home %f
Icon=io.github.lx_snippingtool.SnippingTool
Terminal=false
Categories=Utility;Graphics;
Keywords=screenshot;snip;capture;annotation;redact;
Keywords[pt_BR]=captura;tela;recorte;anotação;ocultar;
MimeType=image/png;image/jpeg;
StartupWMClass=lx-snippingtool
Actions=NewSnip;History;Settings;

[Desktop Action NewSnip]
Name=New Snip
Name[pt_BR]=Nova captura
Exec=lx-snippingtool --mode rect

[Desktop Action History]
Name=Snip History
Name[pt_BR]=Histórico de capturas
Exec=lx-snippingtool --history

[Desktop Action Settings]
Name=Settings
Name[pt_BR]=Ajustes
Exec=lx-snippingtool --settings
```

Ou seja, com `installed = true` e `exec = "/bin/lx"`, o grupo principal termina em:

```ini
Actions=NewSnip;History;Settings;
X-LxSnippingTool-Installed=true

[Desktop Action NewSnip]
```

## Parte D — E/S (instalar e remover)

Funções auxiliares privadas sugeridas (documente-as):
- `fn io_error(path: &Path, err: &std::io::Error) -> DesktopError` → `Io("<caminho>: <err>")`;
- `fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), DesktopError>`: cria os diretórios
  pais (`create_dir_all`), grava num temporário no mesmo diretório
  (`.<nome>.tmp-<pid>`) e faz `rename`; se o `rename` falhar, apaga o temporário;
- `fn read_optional(path: &Path) -> Result<Option<Vec<u8>>, DesktopError>`: `NotFound` → `None`.

```rust
/// Instala ou atualiza o .desktop e o ícone.
pub fn install_desktop_files(data_home: &Path, exe: &Path, icon_svg: &[u8])
    -> Result<InstallReport, DesktopError>
```

Ordem obrigatória (nada é gravado se um passo de validação falhar):
1. `exec = desktop_exec_arg(exe)?`;
2. se o `.desktop` existe e **não** passa em `is_installed_by_us` (leia como UTF-8 com perda) →
   `Err(NotOurs(desktop_file))`;
3. ícone: se existe e é **diferente** de `icon_svg`, mantém (`icon_written = false`); senão grava
   (`icon_written = true`);
4. grava o `.desktop` com `render_desktop_entry(&exec, true)`.

```rust
/// Remove o que foi instalado.
pub fn uninstall_desktop_files(data_home: &Path, icon_svg: &[u8])
    -> Result<UninstallReport, DesktopError>
```

- `.desktop` com marcador → apaga e põe em `removed`; sem marcador → põe em `kept`; ausente → nada;
- ícone idêntico a `icon_svg` → apaga e põe em `removed`; diferente → `kept`; ausente → nada;
- ordem em cada lista: `.desktop` antes do ícone; nunca apaga diretórios; repetir não faz nada.

`//!` do módulo: Módulo `desktop`; Objetivos "Gerar a entrada `.desktop` (lançador, "Abrir com"
para PNG/JPEG e ações) e instalá-la ou removê-la com o ícone no diretório de dados do usuário, de
forma reversível, sem tocar em arquivos que o app não criou"; Principais itens: todos os públicos.

## Bordas que o teste cobre

- XDG: absoluto vence; relativo/vazio cai para `HOME`; sem `HOME` absoluto → `None`.
- Aspas no `Exec` com espaço; cada caractere proibido → erro; nada gravado com caminho ruim.
- Texto: chaves e valores de cada grupo (inclusive `Name[pt_BR]`), marcador só com `installed`.
- Instalar → reinstalar com outro executável (atualiza) → remover → remover de novo.
- `.desktop` alheio: instalar falha sem gravar nada (nem o ícone); remover mantém.
- Ícone alheio: instalar mantém e grava o `.desktop`; remover apaga só o `.desktop`.

## Verificação

1. `scripts/quality-gate.sh --task core`.
2. O texto da Parte C é exatamente o `.desktop` do pacote depois da 2D.7 (um teste da 2D.7
   compara).
