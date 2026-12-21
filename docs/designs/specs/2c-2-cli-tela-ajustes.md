# Tarefa 2C.2 — flag `--settings`, tela inicial aberta nos Ajustes e ação do `.desktop` (`lx-snippingtool`)

> **Delegação:** abre janela real (AGENTS.md §5). O Qwen implementa; o revisor faz o roteiro
> manual do fim.

Pré-requisito: 2C.1 concluída e commitada (`LaunchArgs::settings`, `LaunchIntent::Settings`,
`LaunchError::SettingsConflict` e `settings_command_args` existem em `lx_snip_core::launch`).
Tipo de tarefa: `app`.

Testes de aceite (o agente principal copia e commita antes de começar):
- `docs/designs/specs/2c-tests/cli_settings_acceptance.rs` →
  `crates/lx-snippingtool/src/tests/cli_settings_acceptance.rs`;
- `docs/designs/specs/2c-tests/home_settings_acceptance.rs` →
  `crates/lx-snippingtool/src/tests/home_settings_acceptance.rs`.

Arquivos que você pode alterar:
- `crates/lx-snippingtool/src/cli.rs`;
- `crates/lx-snippingtool/src/home_view.rs`;
- `crates/lx-snippingtool/src/main.rs`;
- `packaging/io.github.lx_snippingtool.SnippingTool.desktop`.

**Não toque em `editor.rs`, `native_ui.rs` nem `native_ui_gtk.py`** (há edições não commitadas do
usuário nesses arquivos em outro checkout). Não altere testes existentes nem `Cargo.toml`.

Siga o `AGENTS.md`:
- `//!` na linha 1 de todo `.rs` alterado, com `Última alteração: 2026-12-21`;
- `///` com `Input:`/`Output:` em toda função;
- `///` com `Armazena:` em todo tipo.

Proibido em linhas novas: `.unwrap()`/`.expect()` fora de testes, `unsafe`, `#[allow(...)]`,
`todo!`, `dbg!`. Nenhuma função com mais de 7 parâmetros.

## Parte A — `cli.rs`

1. Campo novo em `struct Cli`, **depois de `after`**:

   ```rust
   /// Abre os Ajustes: a tela inicial com o painel de preferências já aberto.
   #[arg(long, conflicts_with_all = ["editor", "history", "mode", "delay", "timing", "quick", "after"])]
   pub settings: bool,
   ```

   `--settings` **não** exige `--home` e **não** conflita com `--home`, `--private` nem `--tray`.
   Nenhum outro campo ou atributo muda (em particular, a lista de conflitos de `home` fica igual).
2. Em `Cli::launch_args`, troque a linha `settings: false,` (posta na 2C.1) por
   `settings: self.settings,`.
3. Atualize a linha `Armazena:` de `Cli` (acrescente `settings`) e o `//!` (`Objetivos`: cite
   `--settings`).
4. No fim do arquivo, **depois** do bloco já existente de `cli_acceptance`, acrescente:

   ```rust
   #[cfg(test)]
   #[path = "tests/cli_settings_acceptance.rs"]
   mod cli_settings_acceptance;
   ```

## Parte B — `home_view.rs`

1. Método novo em `impl HomeScreen`, logo depois de `new`:

   ```rust
   /// Abre o painel de Ajustes logo na criação, como se o botão "Ajustes" tivesse sido acionado.
   /// Input: `self` recém-criado e `stamp` com a data e hora locais | Output: `HomeScreen` com o
   /// rascunho das preferências atuais, sem mensagens e com a prévia do nome de arquivo.
   pub fn with_settings_open(mut self, stamp: &Stamp) -> Self
   ```

   Implementação: reutilize o caminho existente, sem duplicar lógica:
   `let _ = self.update_home(HomeMessage::OpenSettings, stamp); self`. (`update_home` já cria o
   `SettingsDraft`, zera `settings_status` e chama `refresh_preview`.)
2. "Voltar" continua como hoje: fecha o painel e mostra a tela inicial na mesma janela. Não crie
   estado novo para "janela aberta só para Ajustes".
3. `//!`: em `Principais itens`, cite `HomeScreen::with_settings_open`. Atualize `Principais
   métodos` do `///` de `HomeScreen` (`new`, `with_settings_open`, `update` e `view`).
4. No fim do arquivo, **depois** do `mod tests { ... }` existente:

   ```rust
   #[cfg(test)]
   #[path = "tests/home_settings_acceptance.rs"]
   mod home_settings_acceptance;
   ```

## Parte C — `main.rs`

1. No `match &launch_plan.intent` de `initial_phase`, **substitua** o braço provisório da 2C.1
   (`LaunchIntent::Settings => { eprintln!(...); std::process::exit(2); }`) por:

   ```rust
   LaunchIntent::Settings => {
       let entries = store.list().unwrap_or_default();
       let recents = recent_items(&entries, std::time::SystemTime::now(), MAX_RECENTS);
       AppPhase::Home(Box::new(
           HomeScreen::new(&config, launch_plan.private_override, recents)
               .with_settings_open(&home_stamp()),
       ))
   }
   ```

   (`unwrap_or_default` é permitido: não é `unwrap`/`expect`.) Todo o resto do caminho da tela
   inicial (abertura da janela Iced, `WindowInfo::Home`, título, `AppMessage::Home`) já é
   dirigido por `AppPhase::Home` e não muda. `--settings` não é captura: não pega a trava de
   instância única (`is_capture_invocation` já é `false`), e pode haver Ajustes abertos ao mesmo
   tempo que um editor ou uma captura.
2. `//!` de `main.rs`: em `Objetivos`, cite "abertura direta dos Ajustes (`--settings`)". Data
   continua `2026-12-21`.

## Parte D — `.desktop`

Em `packaging/io.github.lx_snippingtool.SnippingTool.desktop`:
- `Actions=NewSnip;History;` → `Actions=NewSnip;History;Settings;`;
- acrescente no fim do arquivo, depois do bloco `[Desktop Action History]`, separado por uma
  linha em branco:

  ```ini
  [Desktop Action Settings]
  Name=Settings
  Name[pt_BR]=Ajustes
  Exec=lx-snippingtool --settings
  ```

Os blocos `NewSnip` e `History`, o `Exec=` principal e as demais chaves ficam idênticos.

## Verificação

1. `scripts/quality-gate.sh --task app`.
2. Sem desktop:
   - `cargo run -- --settings --mode rect` e `cargo run -- --home --settings --delay 3` saem com
     erro do `clap` (código 2);
   - `cargo run -- --help` lista `--settings`.
3. Roteiro manual do revisor (GNOME):
   1. `cargo run -- --settings`: abre a janela "Captura de tela — LX Snipping Tool" já no painel
      de Ajustes, com os valores atuais de `~/.config/lx-snippingtool/config.toml`.
   2. "Voltar" mostra a tela inicial (Novo, Gravar, Abrir, Colar, recentes) na mesma janela.
   3. `cargo run -- --home --settings --private`: painel aberto; ao voltar, nenhum recente aparece.
   4. Mude um ajuste, "Salvar", feche; `cargo run -- --settings` de novo mostra o valor gravado.
   5. Com uma captura em andamento (`cargo run -- --mode rect --delay 10`), `cargo run --
      --settings` abre normalmente (sem "Another capture is active").
4. Não altere os testes de aceite. Se um teste antigo quebrar, pare e escale.
