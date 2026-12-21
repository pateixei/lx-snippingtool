# Tarefa 2B.7 — CLI com `--home`, `--private`, `--timing` opcional e precedência (`lx-snippingtool`)

Pré-requisitos: 2B.2 (`lx_snip_core::launch`) e 2B.3 (`lx_snip_core::save_plan`) concluídas.
Tipo de tarefa: `app`, se o gate já tiver o tipo; senão, `unit-tests`.

Arquivos que você pode alterar:
- `crates/lx-snippingtool/src/cli.rs` (novo);
- `crates/lx-snippingtool/src/main.rs`.

Não toque em `editor.rs`, `native_ui.rs`, `native_ui_gtk.py`, em nenhum `Cargo.toml`, nem em
`crates/lx-snippingtool/src/tests/cli_acceptance.rs`, que é o teste de aceite.

Siga o `AGENTS.md`:
- `//!` na linha 1 de todo `.rs` alterado, com `Última alteração: 2026-12-21`;
- `///` com `Input:`/`Output:` em toda função;
- `///` com `Armazena:` em todo tipo.

Proibido em linhas novas: `.unwrap()`/`.expect()` fora de testes, `unsafe`, `#[allow(...)]`,
`todo!`, `dbg!`. Não crie função com mais de 7 parâmetros: o `clippy` reprova e não se pode usar
`#[allow]`.

## Parte A — `cli.rs` (novo)

1. **Mova** de `main.rs` para `cli.rs`, sem mudar o comportamento:
   - os tipos `CliMode`, `Cli`, `CliAfter` e `CliTiming`;
   - os `impl From<CliMode> for CaptureMode`, `From<CliAfter> for AfterCapture` e
     `From<CliTiming> for CaptureTiming`.

   Tipos, campos e variantes passam a ser `pub`, porque `main.rs` os lê.
   `delivery_plan`, `editor_from_reader` e `resolve_live` **ficam** em `main.rs`.
2. Novo `impl From<CliTiming> for TimingPreference` (`Auto`→`Auto`, `Live`→`Live`,
   `Frozen`→`Frozen`).
3. Mudanças em `struct Cli`. Mantenha `#[derive(Debug, Parser)]` e o `#[command(...)]` atual.
   - `delay`:
     `#[arg(long, value_parser = lx_snip_core::launch::parse_delay_arg)] pub delay: Option<u8>`.
     Doc: "Atraso antes da captura: 0, 3, 5 ou 10 segundos.".
   - `timing`: **remova** `default_value = "auto"` e o tipo passa a
     `Option<CliTiming>`, mantendo `value_enum` e
     `conflicts_with_all = ["editor", "history"]`.
   - Novo, `/// Modo privado: não grava a captura no histórico nem mostra recentes.`
     `#[arg(long)] pub private: bool`.
   - Novo, `/// Abre a tela inicial (Novo, Gravar, Abrir, Colar, recentes, histórico e ajustes).`
     `#[arg(long, conflicts_with_all = ["editor", "history", "mode", "delay", "timing", "quick", "after"])] pub home: bool`.
   - Todos os outros campos e atributos (`editor`, `history`, `tray`, `install_shortcut`,
     `hold_clipboard`, `hold_notify`, `hold_offer_edit`, `prototype_live`, `quick`, `after`)
     ficam idênticos.
4. Método novo:

   ```rust
   impl Cli {
       /// Converte as flags de lançamento no contrato puro do núcleo.
       /// Input: `&self` | Output: `LaunchArgs` (flags de bandeja, atalho e internas ficam de fora).
       pub fn launch_args(&self) -> LaunchArgs
   }
   ```

   Os campos de `LaunchArgs` recebem:
   - `mode`: `self.mode.map(CaptureMode::from)`;
   - `delay_secs`: `self.delay`;
   - `timing`: `self.timing.map(TimingPreference::from)`;
   - `after`: `self.after.map(AfterCapture::from)`;
   - `quick`, `private`, `home` e `history`: os campos de mesmo nome;
   - `editor`: `self.editor.clone()`.
5. No fim de `cli.rs`, exatamente:

   ```rust
   #[cfg(test)]
   #[path = "tests/cli_acceptance.rs"]
   mod cli_acceptance;
   ```

   O arquivo de teste usa `super::{Cli, CliTiming}`, `Cli::try_parse_from`, `cli.launch_args()` e
   os campos `tray`, `install_shortcut`, `prototype_live`, `hold_clipboard`, `hold_notify` e
   `hold_offer_edit`.

## Parte B — `main.rs`

1. Acrescente `mod cli;` em ordem alfabética, antes de `mod clipboard;`, e
   `use crate::cli::{Cli, CliMode, CliTiming};`, conforme o que ainda for usado (o teste
   `cli_parses_modes_and_flags` usa `CliMode`). Remova de `main.rs` as definições movidas e os
   imports que ficarem sem uso. Atualize o `//!` (principais itens: tire
   `Cli`/`CliTiming`/`CliAfter` e cite o módulo `cli`).
2. `resolve_live` passa a receber `timing: TimingPreference`, no lugar de `CliTiming`, e chama
   `CaptureTiming::from(timing).decide(support)`. O resto não muda. No teste
   `live_timing_is_explicit_and_never_silently_replaced`, troque `CliTiming::X` por
   `TimingPreference::X`, sem remover asserções.
3. `delivery_plan` ganha o último parâmetro `private: bool` e passa `private` para
   `DeliveryRequest`. O restante do corpo fica igual. Atualize as chamadas: no teste
   `delivery_follows_entry_point_and_explicit_choice`, passe `false`. Acrescente nesse teste,
   sem remover nada, uma asserção com `config` que tenha `save_original_to_history: true`:
   - `delivery_plan(EntryPoint::Window, None, &cfg, true).history == false`;
   - com `false`, `.history == true`.
4. `AppCore` ganha o campo `private: bool`, com doc "Modo privado efetivo desta execução."
   - Em `AppCore::new`, inicialize com `false`, **sem novo parâmetro**. Atualize a lista
     `Armazena:`.
   - Nos dois pontos de `main()` em que `core.origin = origin;` é atribuído (layer-shell e
     `iced::daemon`), atribua também `core.private = private;`.
   - Em `handle_captured_rgba`, a chamada vira
     `delivery_plan(self.origin, self.after, &self.config, self.private)`.
5. Em `copy_editor_png_task`, só grave no histórico se
   `lx_snip_core::save_plan::history_write_allowed(true, self.private)` for `true`. Senão,
   `snip_path = PathBuf::new()`: a notificação sai sem arquivo e nada é gravado em disco.
6. Em `main()`:
   1. Logo depois de carregar a configuração, sanear:
      `Ok(c) => c.sanitized()`. Em erro, continua `AppConfig::default()`.
   2. Na condição da bandeja residente do Windows (`cli.tray && cli.mode.is_none() && ...`),
      acrescente `&& !cli.home`.
   3. Substitua o cálculo atual de `mode` e `delay_secs`
      (`cli.mode.map(...).unwrap_or(...)` e `cli.delay.unwrap_or(...)`) por:

      ```rust
      let launch_plan = match plan_launch(&cli.launch_args()) {
          Ok(plan) => plan,
          Err(err) => {
              eprintln!("{err}");
              std::process::exit(2);
          }
      };
      let (overrides, entry) = match &launch_plan.intent {
          LaunchIntent::Capture { overrides, entry } => (*overrides, *entry),
          _ => (
              LaunchOverrides { private: launch_plan.private_override, ..LaunchOverrides::default() },
              EntryDefaults::default(),
          ),
      };
      let launch = resolve_launch(&overrides, &entry, &config);
      let mode = launch.mode;
      let delay_secs = launch.delay_secs;
      let private = launch.private;
      ```

      Imports: `lx_snip_core::launch::{plan_launch, LaunchIntent}` e
      `lx_snip_core::settings::{resolve_launch, EntryDefaults, LaunchOverrides}`.
   4. `let is_capture_invocation = matches!(launch_plan.intent, LaunchIntent::Capture { .. });`
      Isso substitui `cli.editor.is_none() && !cli.history`.
   5. Logo depois, enquanto a tela inicial não existe (ela entra na tarefa 2B.10), trate
      `LaunchIntent::Home` assim:

      ```rust
      if matches!(launch_plan.intent, LaunchIntent::Home) {
          eprintln!("--home: a tela inicial ainda não está disponível nesta versão");
          std::process::exit(2);
      }
      ```

   6. Temporização:

      ```rust
      let live = match resolve_live(launch.timing, is_wayland, &desktop, mode, delay_secs) {
          Ok(live) => live && is_capture_invocation,
          Err(err) if overrides.timing.is_some() && is_capture_invocation => {
              eprintln!("{err}");
              std::process::exit(2);
          }
          Err(err) => {
              warn!(error = %err, "ao vivo das preferências indisponível; usando congelado");
              false
          }
      };
      ```

      Ao vivo pedido explicitamente na CLI continua encerrando com código 2. Vindo das
      preferências, cai para congelado.
   7. `origin` passa a ser `launch.origin`, no lugar de `if cli.quick { ... }`, e `after` passa a
      `overrides.after`, no lugar de `cli.after.map(...)`. É a mesma semântica: a CLI define
      `after`, e `delivery_plan` continua aplicando `config.after_capture` só para `Window`.
   8. `initial_phase`:
      - `LaunchIntent::Editor(path)` reproduz exatamente o ramo atual de `cli.editor`, inclusive
        `"-"` para stdin;
      - `LaunchIntent::History` → `AppPhase::History(...)`;
      - `Capture` → `AppPhase::Capturing`;
      - `Home` já saiu no passo 5.
   9. Os demais usos de `cli.timing`, `cli.quick`, `cli.after`, `cli.mode` e `cli.delay` em
      `main()` passam a usar os valores resolvidos acima. `cli.tray`, `cli.install_shortcut`,
      `cli.hold_*` e `cli.prototype_live` continuam lidos diretamente.

## Comportamentos que não podem mudar

- `lx-snippingtool --mode rect --timing live --quick` (atalho GNOME), `--mode rect`, `--history`,
  `--editor PATH`, `--editor -`, `--tray`, `--install-shortcut`, `--prototype-live`,
  `--hold-clipboard ...`.
- Sem argumentos: continua iniciando uma captura com o modo e o atraso das preferências.

## Verificação

1. `scripts/quality-gate.sh --task app` (ou `--task unit-tests`).
2. Teste manual rápido, sem precisar de desktop:
   - `cargo run -- --delay 7` sai com código 2 e `atraso inválido '7': use 0, 3, 5 ou 10`;
   - `cargo run -- --home --mode rect` dá erro do `clap`;
   - `cargo run -- --help` lista `--home` e `--private`.
3. Não altere os testes de aceite. Se um teste antigo de `main.rs` quebrar além dos ajustes de
   assinatura descritos acima, pare e escale.
