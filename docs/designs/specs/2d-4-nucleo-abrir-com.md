# Tarefa 2D.4 — Arquivo posicional ("Abrir com") no núcleo de lançamento

Pré-requisitos: 2D.3 concluída (ou qualquer commit com a 2C).
Tipo de tarefa: **`unit-tests`**, não `core`: o campo novo de `LaunchArgs` quebra o literal de
struct em `Cli::launch_args` (`cli.rs`), e o escopo `core` recusa arquivos do binário. A correção
no binário é **uma linha** (Parte C). Nada além dela.

Teste de aceite (o agente principal copia e commita antes):
`docs/designs/specs/2d-tests/launch_open_tests.rs` → `crates/lx-snip-core/tests/launch_open_tests.rs`.

Arquivos que você pode alterar:
- `crates/lx-snip-core/src/launch.rs`;
- `crates/lx-snippingtool/src/cli.rs` (só a linha da Parte C).

Não toque em testes existentes, em `main.rs`, `.desktop` nem `Cargo.toml`.

Siga o `AGENTS.md` (`//!` com a data do dia, `///` Input/Output e Armazena). Proibido em linhas
novas: `.unwrap()`/`.expect()` fora de testes, `unsafe`, `#[allow(...)]`, `todo!`, `dbg!`.

## Parte A — tipos (`launch.rs`)

1. `LaunchArgs` ganha, **por último** (depois de `settings`):

   ```rust
   /// Arquivo posicional a abrir no editor (o `%f` do `.desktop`, usado por "Abrir com").
   pub open_file: Option<PathBuf>,
   ```

   Padrão `None` (o `Default` derivado continua). Atualize `Armazena:`.
2. `LaunchError` ganha, **por último**:

   ```rust
   /// Arquivo posicional combinado com uma flag incompatível; guarda o nome da flag.
   #[error("a file to open cannot be combined with {0}")]
   OpenConflict(&'static str),
   ```

## Parte B — regras (`launch.rs`)

1. Em `plan_launch`, um ramo novo **antes** do ramo de `--home`/`--settings`:

   ```rust
   let intent = if let Some(file) = &args.open_file {
       if let Some(flag) = open_conflict(args) {
           return Err(LaunchError::OpenConflict(flag));
       }
       LaunchIntent::Editor(file.clone())
   } else if args.home || args.settings {
       // ... resto igual
   ```

   `private_override` continua calculado antes (vale também para o arquivo).
2. Função privada nova, antes de `home_conflict`:

   ```rust
   /// Procurar a primeira flag incompatível com um arquivo posicional.
   /// Input: `args` com `open_file` presente | Output: o nome da primeira flag em conflito
   /// (`"--editor"`, `"--settings"`, `"--history"`, `"--mode"`, `"--quick"`, `"--after"`,
   /// `"--timing"` ou `"--delay"`, nesta ordem) ou `None`; `--home`, `--private` e `--tray` são
   /// aceitos.
   fn open_conflict(args: &LaunchArgs) -> Option<&'static str>
   ```

   `--home` é aceito porque o `.desktop` usa `Exec=lx-snippingtool --home %f`: sem arquivo abre a
   tela inicial, com arquivo abre o editor. `--delay` com arquivo é conflito mesmo com valor
   inválido (não vira `InvalidDelay`).
3. Atualize a doc de `plan_launch`: nova regra 2 ("Com arquivo posicional, o primeiro conflito
   ... devolve `OpenConflict`; sem conflito a intenção é `Editor(arquivo)`, mesmo com `--home`")
   e renumere as seguintes.
4. Função pública nova, no fim do arquivo:

   ```rust
   /// Montar os argumentos do processo filho que abre um arquivo em outro editor.
   /// Input: `path` do arquivo e `private` com o modo privado efetivo | Output: `["--editor",
   /// path]`, seguido de `"--private"` quando `private` é `true`; o caminho é repassado sem
   /// conversão para texto (nomes que não são UTF-8 continuam válidos).
   pub fn editor_command_args(path: &Path, private: bool) -> Vec<OsString>
   ```

   Implementação: `vec![OsString::from("--editor"), path.as_os_str().to_os_string()]` e, se
   `private`, `OsString::from("--private")`. Imports: `use std::ffi::OsString;` e
   `use std::path::{Path, PathBuf};`.
5. `//!`: cite o arquivo posicional ("Abrir com") em `Objetivos` e `editor_command_args` em
   `Principais itens`.

## Parte C — uma linha no binário (temporária até a 2D.5)

`crates/lx-snippingtool/src/cli.rs`, em `Cli::launch_args`, logo depois de
`settings: self.settings,`, acrescente exatamente:

```rust
open_file: None,
```

(A 2D.5 troca por `open_file: self.file.clone(),`.) O `//!` de `cli.rs` já tem a data do dia ou
recebe a data do dia.

## Bordas que o teste cobre

- Só arquivo, e `--home` + arquivo → `Editor(arquivo)`; `--home` sem arquivo → `Home`.
- `--private` com arquivo → `private_override == Some(true)`.
- Conflitos na ordem documentada; `--delay 7` com arquivo → `OpenConflict("--delay")`.
- Mensagem `"a file to open cannot be combined with --mode"`.
- `--editor` sem arquivo continua igual.
- `editor_command_args` com espaços, com `--private` e com nome não UTF-8 (Unix).

## Verificação

1. `scripts/quality-gate.sh --task unit-tests`.
2. Revisor: o diff do binário tem só a linha da Parte C.
