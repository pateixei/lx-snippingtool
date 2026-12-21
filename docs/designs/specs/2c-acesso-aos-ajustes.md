# 2C — Acesso aos Ajustes a partir do editor (visão geral)

**21/12/2026.** Pedido do usuário: o editor (janela aberta depois de capturar, colar ou abrir uma
imagem) precisa dar acesso aos Ajustes, e não só a tela inicial; senão fica contraintuitivo. Este
documento orienta o agente principal. Cada tarefa `2c-N-*.md` é autocontida e vai para o Qwen com
`scripts/qwen.sh session <tipo> --prompt-file docs/designs/specs/2c-N-*.md`.

## 1. Situação atual

- Os Ajustes existem só como painel da tela inicial (`home_view.rs`: botão "Ajustes" →
  `HomeMessage::OpenSettings` → `HomeIntent::OpenSettings` → `HomeScreen::settings =
  Some(SettingsDraft)`), dentro de `AppPhase::Home`, aberta com `--home`.
- Há dois editores com o mesmo cabeçalho (New, History, Desfazer/Refazer | tema, Save, Copy):
  - GTK/Libadwaita, embutido em `native_ui_gtk.py` (`build_editor`, linhas ~963–1011). Cada botão
    chama `trigger_host_cmd({"cmd": ...})`, que emite JSON no `stdout`; `native_ui.rs` converte
    com `parse_editor_event` em `NativeEditorEvent`; `main.rs` trata em
    `AppMessage::NativeEditorEvent`.
  - Iced, em `editor.rs` (`EditorState::view`, linhas ~646–740). O botão gera `EditorMessage`,
    `EditorState::update` devolve `EditorAction` e `main.rs` trata em `AppMessage::Editor`.
- New e History do editor **fecham o editor**: `new_capture()` e `open_history_window()` trocam
  `AppCore::phase`. O `AppCore` tem uma única fase por processo.
- A tela inicial já dispara capturas em **outro processo** (`spawn_capture` + `capture_command_args`).
- Trava de instância única: só invocações de captura a pegam (`is_capture_invocation`); `--home`,
  `--history` e `--editor` não.

## 2. Decisão: Ajustes em outro processo (`--home --settings`)

Ao clicar em "Ajustes", o editor cria um processo filho `lx-snippingtool --home --settings
[--private]` (argumentos de `lx_snip_core::launch::settings_command_args`) com o mesmo
`spawn_capture` que a tela inicial usa. O filho abre a tela inicial já com o painel de Ajustes
aberto. O editor fica como está.

Alternativas descartadas:
- **Trocar a fase do `AppCore` para `Home`**, como History faz: fecharia o editor e perderia a
  imagem e as anotações não salvas. Inaceitável.
- **Abrir uma segunda janela Iced no mesmo processo** com o painel: exigiria duas fases ao mesmo
  tempo (`AppPhase` é única), mexendo em `view`, `title`, `WindowClosed` e no fluxo do editor GTK,
  que corre em outro processo Python. Muito mais código, e boa parte dele em `main.rs`, que já tem
  3.900 linhas.
- **Painel de Ajustes dentro do editor GTK (Python)**: duplicaria toda a lógica de
  `prefs_form`/`home_view` em Python e mexeria muito no arquivo com edições pendentes do usuário.

Por que é simples e robusto:
- Reaproveita o que já existe e está testado: `HomeScreen`, `SettingsDraft`, a gravação atômica de
  `config.toml` e `spawn_capture`. Do lado da interface, só entra um botão em cada editor.
- `--settings` não é captura: não pega a trava, então abre mesmo com uma captura ativa e não
  bloqueia um "New" posterior.
- Se o filho falhar, o editor mostra uma mensagem na barra de status e continua funcionando.
- O mesmo `--settings` serve para uma ação nova do `.desktop` ("Settings"/"Ajustes").

O que vale depois de gravar os Ajustes, com o editor já aberto:
- **Salvar** relê `config.toml` (`config_for_save`, 2C.3): formato, qualidade JPEG, pasta e padrão
  de nome novos valem já no próximo Save.
- **Tema do editor aberto:** não muda (o editor tem o próprio botão de tema). O tema gravado vale
  nas próximas janelas.
- **Modo privado, modo e atraso de captura, temporização, destino após captura e opacidade:**
  valem nas próximas aberturas/capturas. O "New" do editor já aberto usa os valores do lançamento.
- Outros usos de `self.config` no mesmo processo passam a ver os valores novos depois do primeiro
  Save, porque `config_for_save` atualiza `self.config`. O Copy do editor não lê `self.config`.

`--settings` sozinho é aceito (equivale a `--home --settings`). O filho recebe `--home
--settings` explícitos. `--private` é repassado quando o processo do editor está em modo privado,
para a tela inicial atrás dos Ajustes não mostrar recentes.

## 3. Tarefas (sequenciais)

| Tarefa | Arquivo | Tipo (gate/qwen) | Escopo | Teste de aceite (de `docs/designs/specs/2c-tests/`) → destino |
|---|---|---|---|---|
| 2C.1 | `2c-1-nucleo-settings.md` | `unit-tests` (\*) | `lx-snip-core/src/launch.rs` + 1 linha em `cli.rs` + 1 braço em `main.rs` | `launch_settings_tests.rs` → `crates/lx-snip-core/tests/` |
| 2C.2 | `2c-2-cli-tela-ajustes.md` | `app` | `cli.rs`, `home_view.rs`, `main.rs`, `.desktop` | `cli_settings_acceptance.rs` e `home_settings_acceptance.rs` → `crates/lx-snippingtool/src/tests/` |
| 2C.3 | `2c-3-botao-ajustes-editores.md` | `app` | `editor.rs` (8 hunks), `native_ui_gtk.py` (3 hunks), `native_ui.rs`, `icons.rs`, `main.rs` | `editor_settings_acceptance.rs` e `native_settings_acceptance.rs` → `crates/lx-snippingtool/src/tests/` |

(\*) A 2C.1 não pode ser `core`: o campo novo de `LaunchArgs` e a variante nova de `LaunchIntent`
quebram a compilação do binário em `Cli::launch_args` (literal de struct) e no `match` de
`initial_phase` em `main.rs`. Os testes antigos não quebram: eles usam `..LaunchArgs::default()` e
`other => panic!`. A spec manda corrigir só esses dois pontos, de forma provisória (`settings:
false` e um braço que sai com código 2, como a 2B.7 fez com `--home`). O revisor confere que o
diff do binário tem só isso. Alternativa: rodar a 2C.1 como `core` e o próprio agente principal
aplicar as duas linhas antes do gate.

Como os testes entram: copie e commite os testes **da tarefa corrente**, logo antes de iniciá-la.
Testes de uma tarefa futura não compilam e reprovariam o gate (`cargo test --workspace` e
`clippy --all-targets`). Os testes do binário entram por `#[cfg(test)] #[path = "tests/..."]`:
- `cli_settings_acceptance` em `cli.rs`;
- `home_settings_acceptance` em `home_view.rs`;
- `editor_settings_acceptance` em `main.rs` (de propósito fora de `editor.rs`, para não somar
  hunks ali);
- `native_settings_acceptance` em `native_ui.rs`, só no Linux.

Validação feita nesta especificação: num worktree descartável, um protótipo das três tarefas
compilou e passou nos cinco testes de aceite e em toda a suíte (313 testes), com `clippy -D
warnings` e `cargo fmt` limpos. O merge simulado com o zoom do usuário (`git merge-file`) deu 0
conflitos em `native_ui_gtk.py` e 1 em `editor.rs`, só no cabeçalho `//!`. Os arquivos de teste já
passaram por `rustfmt --check`.

## 4. Restrição: edições pendentes do usuário (zoom)

`editor.rs` (+563/−53) e `native_ui_gtk.py` (+204) têm edições não commitadas em
`/home/paulo/projects/lx-snippingtool` (base `03e2bf0`, idêntica ao `HEAD` atual nesses arquivos).
A 2C.3 limita as mudanças a hunks pequenos, posicionados longe dos hunks do zoom:
- `editor.rs`:
  - as variantes novas entram **antes** de `NewCapture`, não no fim dos enums, onde o zoom insere;
  - o braço de `update` entra antes de `ToggleTheme`, a 7 linhas da inserção do zoom (depois da
    linha 642);
  - o botão e o `row!` ficam em 675–692, região que o zoom não toca;
  - o único conflito inevitável é a linha 4 (data do `//!`, exigida pelo AGENTS.md e pelo gate),
    que o zoom também alterou junto com as linhas 2–3. Resolução trivial.
- `native_ui_gtk.py`: o ícone entra na linha 104, a 22 linhas do hunk de CSS do zoom (linha 82);
  o botão entra nas linhas 970–991, a mais de 70 linhas dos hunks do zoom (875–897 e 1374+).

## 5. Decisões que dependem do usuário

1. **Posição e rótulo do botão:** proposto `New | History | Ajustes | ↶ ↷`, com engrenagem e o
   rótulo em português ("Ajustes"), embora New, History, Save e Copy estejam em inglês. A
   alternativa é um botão só com ícone (engrenagem) à direita, junto do tema, com dica
   "Ajustes".
2. **Salvar relê `config.toml`** (`config_for_save`). Proposto: sim. Sem isso, os Ajustes gravados
   só valem quando o editor for reaberto.
3. **"Voltar" na janela aberta pelo editor:** proposto mostrar a tela inicial (comportamento atual
   do painel, sem estado novo). A alternativa é fechar a janela, o que pede um campo novo em
   `HomeScreen`.

## 6. Riscos

- **Clique duplo abre duas janelas de Ajustes**: não há trava para os Ajustes. As duas gravam o
  mesmo `config.toml` de forma atômica, e a última gravação vence. Mitigação futura, se
  incomodar: ignorar cliques por ~1,5 s com um `Instant` no `AppCore`.
- **Preferências que não se propagam:** o editor aberto não muda de tema, e o "New" dele usa o
  modo e o atraso do lançamento. Isso está documentado acima. O usuário pode estranhar se mudar o
  modo padrão e clicar em New no mesmo editor.
- **Conflito no cabeçalho de `editor.rs`** ao integrar o zoom. É esperado e trivial (seção 4).
- **Arquivo instalado:** o atalho Ctrl+Shift+S e o `.desktop` usam a cópia em `~/.local/bin` (ver
  a memória do projeto). Depois da 2C.2/2C.3, é preciso reinstalar para o botão e a ação
  "Ajustes" aparecerem fora do `cargo run`.
- **Qwen e Python:** o gate só faz `ast.parse` do Python. O conteúdo é garantido pelos testes
  textuais de `native_settings_acceptance.rs` e pelo roteiro manual da 2C.3, que o revisor
  precisa executar (o teste não abre janela).
- **Windows:** `spawn_capture` usa `current_exe`, que funciona no Windows, mas o caminho Iced dos
  Ajustes nunca foi testado lá.
