# Tarefa 2C.1 — `--settings` no núcleo de lançamento (`lx-snip-core::launch`)

Pré-requisitos: 2B concluída (commit `8da8825` ou posterior).
Tipo de tarefa: **`unit-tests`**, não `core`. Motivo: o novo campo de `LaunchArgs` e a nova
variante de `LaunchIntent` quebram a compilação de dois pontos do binário (`cli.rs` e `main.rs`),
e o escopo `core` do gate recusa qualquer arquivo fora de `crates/lx-snip-core/`. As duas
correções no binário são de uma linha cada e estão descritas na Parte C. Nada além delas.

Teste de aceite (o agente principal copia antes de começar, já commitado):
`docs/designs/specs/2c-tests/launch_settings_tests.rs` → `crates/lx-snip-core/tests/launch_settings_tests.rs`.

Arquivos que você pode alterar:
- `crates/lx-snip-core/src/launch.rs`;
- `crates/lx-snippingtool/src/cli.rs` (só a linha da Parte C.1);
- `crates/lx-snippingtool/src/main.rs` (só o braço da Parte C.2).

Não toque em nenhum teste existente (`crates/*/tests/*` e `src/tests/*` são protegidos), em
`editor.rs`, `native_ui.rs`, `native_ui_gtk.py`, `home_view.rs` nem em `Cargo.toml`.

Siga o `AGENTS.md`:
- `//!` na linha 1 de todo `.rs` alterado, com `Última alteração: 2026-12-21`;
- `///` com `Input:`/`Output:` em toda função;
- `///` com `Armazena:` em todo tipo.

Proibido em linhas novas: `.unwrap()`/`.expect()` fora de testes, `unsafe`, `#[allow(...)]`,
`todo!`, `dbg!`. Nenhuma função com mais de 7 parâmetros.

## Parte A — tipos (`launch.rs`)

1. `LaunchArgs` ganha, **por último** (depois de `editor`), o campo:

   ```rust
   /// Indica a abertura direta dos Ajustes (tela inicial com o painel de preferências aberto).
   pub settings: bool,
   ```

   O `#[derive(..., Default)]` continua: o padrão é `false`. Atualize a linha `Armazena:` do tipo
   (acrescente `settings`).
2. `LaunchIntent` ganha a variante, **logo depois de `Home`**:

   ```rust
   /// Abrir a tela inicial já com o painel de Ajustes aberto.
   Settings,
   ```

   Atualize `Armazena:` (variantes `Home`, `Settings`, `History`, `Editor` e `Capture`).
3. `LaunchError` ganha a variante, **depois de `InvalidDelay`**:

   ```rust
   /// `--settings` sem `--home` combinado com uma flag incompatível; guarda o nome da flag.
   #[error("--settings cannot be combined with {0}")]
   SettingsConflict(&'static str),
   ```

   Atualize `Armazena:` (`HomeConflict`, `InvalidDelay` e `SettingsConflict`).

## Parte B — regras (`launch.rs`)

1. `plan_launch` passa a tratar `--home` e `--settings` juntos. O primeiro ramo vira:

   ```rust
   let intent = if args.home || args.settings {
       if let Some(flag) = home_conflict(args) {
           return Err(if args.home {
               LaunchError::HomeConflict(flag)
           } else {
               LaunchError::SettingsConflict(flag)
           });
       }
       if args.settings {
           LaunchIntent::Settings
       } else {
           LaunchIntent::Home
       }
   } else if let Some(editor) = &args.editor {
   ```

   Os demais ramos (`Editor`, `History`, `Capture`) não mudam. `home_conflict` **não muda**: a
   lista e a ordem de conflitos (`--editor`, `--history`, `--mode`, `--quick`, `--after`,
   `--timing`, `--delay`) é a mesma para `--settings`. `--private` e `--tray` não conflitam.
   Atualize a doc de `plan_launch`, regra 2: "Com `--home` e/ou `--settings`, o primeiro conflito
   ... devolve `HomeConflict` (se `--home` estiver presente) ou `SettingsConflict` (só
   `--settings`); sem conflito, a intenção é `Settings` quando `--settings` está presente e `Home`
   caso contrário." Atualize também a doc de `home_conflict` ("incompatível com a tela inicial ou
   com os Ajustes").
2. Função nova, no fim do arquivo:

   ```rust
   /// Montar os argumentos do processo filho que abre os Ajustes a partir do editor.
   /// Input: `private` com o modo privado efetivo do processo atual | Output: `["--home",
   /// "--settings"]`, seguido de `"--private"` quando `private` é `true`; nunca inclui flags de
   /// captura, editor ou histórico.
   pub fn settings_command_args(private: bool) -> Vec<String>
   ```

3. Cabeçalho `//!`: em `Objetivos`, cite "a abertura direta dos Ajustes (`--settings`)" e "os
   argumentos do processo filho que abre os Ajustes"; em `Principais itens`, acrescente
   `settings_command_args`.

## Parte C — duas correções de compilação no binário (temporárias até a 2C.2)

1. `crates/lx-snippingtool/src/cli.rs`, em `Cli::launch_args`, logo depois de
   `editor: self.editor.clone(),`, acrescente exatamente:

   ```rust
   settings: false,
   ```

   (A flag `--settings` só entra na 2C.2, que troca esta linha por `settings: self.settings,`.)
2. `crates/lx-snippingtool/src/main.rs`, em `main()`, no `match &launch_plan.intent` que monta
   `initial_phase` (braços `Editor`, `History`, `Home`, `Capture`, por volta da linha 3607),
   acrescente **antes** de `LaunchIntent::Capture { .. } => AppPhase::Capturing,`:

   ```rust
   LaunchIntent::Settings => {
       eprintln!("--settings: os Ajustes diretos ainda não estão disponíveis nesta versão");
       std::process::exit(2);
   }
   ```

   Nenhum outro ponto de `main.rs` muda (os `matches!(..., LaunchIntent::Capture { .. })` e o
   `_ =>` que extrai `overrides` já cobrem a variante nova). Os cabeçalhos de `cli.rs` e `main.rs`
   já estão com `2026-12-21`; mantenha.

## Bordas que o teste de aceite cobre

- `--settings` sozinho e `--home --settings` → `LaunchIntent::Settings`; com `--private`,
  `private_override == Some(true)`.
- `--home` sem `--settings` continua `LaunchIntent::Home` (regressão).
- `--settings` + flag incompatível → `SettingsConflict(flag)`, na ordem documentada; com `--home`
  presente, continua `HomeConflict(flag)`.
- `--settings --delay 7` é conflito (`SettingsConflict("--delay")`), não `InvalidDelay`.
- `settings_command_args(false) == ["--home", "--settings"]`,
  `settings_command_args(true) == ["--home", "--settings", "--private"]`.

## Verificação

1. `scripts/quality-gate.sh --task unit-tests`.
2. Os testes antigos (`launch_tests.rs`, `cli_acceptance.rs`) precisam continuar passando sem
   alteração. Se algum quebrar, pare e escale.
3. Revisor: confira que o diff do binário tem só as duas mudanças da Parte C.
