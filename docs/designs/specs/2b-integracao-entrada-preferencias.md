# 2B — Integração de entrada e preferências (visão geral)

**21/12/2026.** Fase 2, incremento 1 ("Entrada e preferências") do `docs/designs/plano-implementacao.md`
e da seção 2.1 do `docs/designs/plano-tecnico.md`. Esses dois planos ainda não estão versionados:
estão só no checkout principal (`/home/paulo/projects/lx-snippingtool/docs/designs/`). O núcleo da 2A
(`lx-snip-core::settings` e `config.rs` estendido) já está mesclado. Este documento orienta o
agente principal. Cada tarefa `2b-N-*.md` é autocontida e vai para o Qwen com
`scripts/qwen.sh session <tarefa> --prompt-file docs/designs/specs/2b-N-*.md`.

## 1. O gate e os tipos de tarefa hoje (leitura de `scripts/quality-gate.sh` e `scripts/qwen.sh`)

- `qwen.sh` aceita só os tipos `core`, `unit-tests`, `docs` e `pr-triage` (`VALID_TASKS` e o
  `allowed_tasks` padrão em `~/.config/lx-snippingtool-dev/qwen.json`). `qwen_session.py` não tem
  lista própria e só consulta `allowed_tasks`.
- `quality-gate.sh --task` aceita `general`, `core`, `unit-tests`, `docs` e `pr-triage`. O escopo
  (`scope_ok`) funciona assim:
  - `core`: só caminhos que começam com `crates/lx-snip-core/`. **Arquivos de `crates/lx-snippingtool/`
    e de `packaging/` ficam fora do escopo e reprovam a tarefa.**
  - `docs`: `docs/` ou `*.md`.
  - `pr-triage`: nenhum arquivo pode mudar.
  - `unit-tests` e `general`: **qualquer caminho passa**. Hoje a única forma de delegar mudanças
    no binário é usar `unit-tests`, um tipo que não foi pensado para isso: ele não limita o escopo.
- Em qualquer tipo de tarefa, o gate também:
  - bloqueia os arquivos protegidos (`AGENTS.md` e os três scripts) e qualquer arquivo que já
    exista e case com `crates/*/tests/*`. O `*` do `fnmatch` também casa com `/`, então
    `crates/lx-snippingtool/src/tests/cli_acceptance.rs` fica protegido depois de commitado;
  - recusa, em linhas adicionadas, `unsafe`, `#[ignore]`, `#[allow(...)]`, `todo!`,
    `unimplemented!` e `dbg!`, além de `.unwrap()`/`.expect()` fora de código de teste;
  - exige o cabeçalho `//!` com `Última alteração: <data de hoje>` em todo `.rs` alterado;
  - roda `fmt --check`, `clippy --locked -D warnings`, `doc` e `test --workspace`.
- Consequências para esta etapa:
  1. As tarefas 2B.1 a 2B.6 (núcleo) usam `--task core` sem mudar nada nos scripts.
  2. As tarefas 2B.7 a 2B.10 (binário, `.desktop`) só passam hoje como `unit-tests`, que não
     limita o escopo. Patch mínimo recomendado. Os scripts são protegidos: a decisão é sua e do
     usuário, e quem aplicar usa `--allow-protected`.
     - `scripts/quality-gate.sh`: em `usage`, `--task` passa a listar `app`. No
       `case "$TASK" in`, a lista vira `general|core|app|unit-tests|docs|pr-triage) ;;`. Em
       `scope_ok`, antes do `return True` final, entra:
       ```python
       if task == "app":
           return (path.startswith("crates/lx-snippingtool/")
                   or path == "packaging/io.github.lx_snippingtool.SnippingTool.desktop")
       ```
     - `scripts/qwen.sh`: em `usage` (linha "Valid task types"), em `VALID_TASKS` e no
       `allowed_tasks` padrão de `ensure_config`, a lista vira
       `["core", "app", "unit-tests", "docs", "pr-triage"]`. Para configs já existentes, rodar
       `scripts/qwen.sh auto --all` depois do patch.
     - `AGENTS.md` §5 ("Tipos de tarefa") passa a citar `app` (só `crates/lx-snippingtool/` e o
       `.desktop`), com a mesma ressalva: interface e portal não são delegados por padrão.
  3. **Todos os testes de aceite já estão escritos, mas não podem ser commitados juntos.** O gate
     roda `cargo test --workspace` e `clippy --all-targets`, então um arquivo de teste de uma
     tarefa futura que não compila reprova a tarefa atual. Commite só os testes da tarefa
     corrente, logo antes de iniciá-la (tabela da seção 4).

## 2. Decisões de arquitetura

1. **A lógica pura vai para `lx-snip-core`, em módulos novos.** O binário não tem alvo de
   biblioteca, então testes de integração em `crates/lx-snippingtool/tests/` não enxergam os
   tipos dele. Criar `src/lib.rs` no binário dividiria o crate e arriscaria colisão de nomes no
   `cargo doc`. O núcleo já tem `image`, `serde` e `thiserror`, roda sem desktop e seus testes em
   `tests/` ficam protegidos pelo gate. A camada `core/` do plano técnico admite "políticas,
   formatos e contratos portáveis": nenhum dos módulos novos usa `iced`, D-Bus ou janela.
   - `launch` traduz flags em `LaunchPlan` e monta a linha de comando da captura disparada pela
     tela inicial;
   - `save_plan` cuida de `Stamp` a partir do relógio, da pasta padrão, da sugestão de
     nome/pasta, do formato final e das regras de modo privado;
   - `import` decodifica PNG/JPEG com limites (abrir arquivo e colar);
   - `prefs_form` é o rascunho do formulário de Ajustes;
   - `home` é o redutor da tela inicial e cuida dos recentes.

   O plano técnico chama esses itens de `app/home.rs` e `app/settings.rs`. Ficam no núcleo pela
   testabilidade, e o binário mantém só a casca.
2. **A CLI sai de `main.rs` para `crates/lx-snippingtool/src/cli.rs`**, que o plano técnico já
   prevê como `app/cli.rs`. Os testes de aceite do `clap` ficam em `src/tests/cli_acceptance.rs`,
   incluídos por `#[cfg(test)] #[path = "tests/cli_acceptance.rs"] mod cli_acceptance;`: rodam
   sem desktop e o gate os protege.
3. **A tela inicial e os Ajustes são feitos em Iced, em arquivos novos.** São eles
   `crates/lx-snippingtool/src/home_view.rs`, com a tela inicial e o painel de Ajustes na mesma
   janela, e `image_sources.rs`, com o diálogo "Abrir" e a leitura da área de transferência.
   - Motivos:
     - o plano técnico diz "Primeira versão Home/Settings em Iced";
     - a UI GTK vive em `native_ui_gtk.py`, embutido por `include_str!` em `native_ui.rs`, e esse
       arquivo e o `editor.rs` têm edições não commitadas do usuário em outro checkout. Uma tela
       GTK exigiria mexer neles ou criar um segundo script Python com o protocolo de mensagens
       duplicado.
   - Nada nesta etapa toca `editor.rs` nem `native_ui_gtk.py`. Os arquivos existentes que mudam
     são `main.rs`, `overlay.rs`, a mudança mínima descrita na 2B.8, e o `.desktop`.
4. **Os Ajustes são um painel dentro da janela da tela inicial**, alternado por
   `Option<SettingsDraft>`, e não uma segunda janela. `AppCore` tem uma só `phase` e todas as
   janelas Iced são abertas e fechadas por fase: uma janela extra exigiria duas fases
   simultâneas.
5. **"Novo" e "Gravar" na tela inicial disparam um processo filho**
   (`current_exe` + `capture_command_args`), e a tela inicial encerra.
   - Assim o filho reaproveita sem mudanças a seleção ao vivo, que roda antes da interface em
     `main()`, o runner layer-shell (KDE/wlroots), escolhido na partida só para invocações de
     captura, e a trava de instância única.
   - Capturar no mesmo processo perderia o modo ao vivo e o layer-shell.
   - Antes de disparar, a janela da tela inicial é fechada e há uma espera de 250 ms, para a
     própria janela não sair na captura congelada.
6. **Relógio local sem dependência nova.**
   - O `Cargo.lock` não tem `chrono`, `time` nem `jiff`. `libc` existe só no binário Linux, mas
     `localtime_r` exige `unsafe`, que o gate proíbe.
   - Na falta de aprovação para uma dependência, o `Stamp` é calculado pela função pura
     `save_plan::stamp_from_unix(segundos_unix, deslocamento_utc)`. O deslocamento vem de
     `date +%z`, lido por `save_plan::parse_utc_offset`, num arquivo fino do binário
     (`local_clock.rs`).
   - Se o comando falhar, e sempre no Windows, usa UTC e registra um `warn!`.
   - Alternativa recomendada: aprovar `jiff`, que lê `/etc/localtime`/`TZ` e funciona no
     Windows. Só `local_clock.rs` mudaria.
7. **"Salvar" usa as preferências no Linux.**
   - É uma função nova, `save_dialog::save_with_preferences`. Ela abre o diálogo do portal já
     com a pasta (`save_dir` ou `Imagens/Screenshots`), um nome livre gerado pelo padrão e o
     filtro do formato preferido. Depois aplica a extensão e a qualidade com
     `export_for_chosen_path`.
   - As duas chamadas a `save_as_via_portal` em `main.rs` (Iced e GTK) passam a usar essa função
     no Linux.
   - No Windows nada muda: o diálogo atual usa `unsafe` (proibido em linhas novas) e mora em
     `editor.rs`.
   - Não existe salvamento automático nesta etapa: `AppConfig` não tem a chave, e o plano deixa
     auto-save para o incremento 6.
8. **A opacidade vira uma preferência nova**, `AppConfig::overlay_opacity`, em porcentagem: 38 de
   padrão, que é o 0,38 fixo de hoje, e teto de 90. Ela vale para o seletor congelado
   (`overlay.rs`). O seletor ao vivo (`capture_live.rs`/`live_bar.rs`) fica como está e o caso
   está anotado nos riscos. É a única mudança em `config.rs`; a mesma tarefa adiciona
   `ThemePreference::resolve_dark`.
9. **`--delay` passa a aceitar só 0, 3, 5 ou 10** (`value_parser = parse_delay_arg`), com a
   mensagem `atraso inválido '7': use 0, 3, 5 ou 10`. Hoje `--delay 7` funciona, e o núcleo
   descartaria o valor em silêncio. Um erro explícito é melhor que um atraso diferente do pedido.
   Ver a decisão D2.
10. **`--timing` passa a ser `Option<CliTiming>`**, e a precedência é resolvida por
    `settings::resolve_launch`.
    - Ao vivo pedido **explicitamente na CLI** e indisponível continua encerrando com código 2,
      como hoje.
    - Ao vivo vindo das preferências e indisponível cai para congelado, com um `warn!`. Sem isso,
      `timing = "live"` nas preferências quebraria `--mode window`.
    - O atalho do GNOME (`--mode rect --timing live --quick`) não muda.
11. **Modo privado** (efetivo = `--private` ou `private_mode` das preferências) bloqueia:
    - (a) a gravação no histórico após a captura (`DeliveryRequest.private`, já tratado por
      `delivery::resolve`, mas `main.rs` hoje não repassa o valor);
    - (b) a gravação no histórico ao copiar do editor (`copy_editor_png_task` hoje sempre chama
      `store.save_png`);
    - (c) os recentes da tela inicial, que não são exibidos e não geram miniaturas, como
      `ThumbnailCache` "sem miniaturas em modo privado".

    O modo privado **não** bloqueia salvar explicitamente, abrir o histórico de forma explícita,
    copiar, nem a edição pela notificação a partir da memória. Notificações continuam, mas sem
    arquivo associado.
12. **Recentes** são as últimas `MAX_RECENTS` = 8 entradas do `SnipStore`, o histórico gerenciado,
    da mais nova para a mais antiga. Não há uma nova lista persistida de arquivos abertos ou
    salvos.
13. **Padrão de nome inválido nas preferências.**
    - A tela de Ajustes bloqueia o salvamento e mostra `describe_file_name_error`.
    - Um arquivo editado à mão com padrão inválido não quebra o salvamento: `suggest_save` cai
      para `DEFAULT_FILE_NAME_PATTERN`.
    - Registrado, fora de escopo: `render_file_name` não trata nomes reservados do Windows
      (`CON`, `NUL` etc.).
14. **`EntryPoint::Quick` sem `--after`** continua dependendo de `delivery::resolve`, que copia
    sem abrir o editor. `resolve_launch` devolve `after = None` para `Quick`. `delivery_plan` em
    `main.rs` é mantido, só ganha o parâmetro `private`.

## 3. Ordem das tarefas

| # | Arquivo de spec | `--task` | Arquivos que pode alterar | Depende de |
|---|---|---|---|---|
| 2B.1 | `2b-1-config-opacidade-tema.md` | `core` | `lx-snip-core/src/config.rs` | — |
| 2B.2 | `2b-2-launch.md` | `core` | `lx-snip-core/src/launch.rs` (novo), `lib.rs` | — |
| 2B.3 | `2b-3-save-plan.md` | `core` | `lx-snip-core/src/save_plan.rs` (novo), `lib.rs` | — |
| 2B.4 | `2b-4-import.md` | `core` | `lx-snip-core/src/import.rs` (novo), `lib.rs` | — |
| 2B.5 | `2b-5-prefs-form.md` | `core` | `lx-snip-core/src/prefs_form.rs` (novo), `lib.rs` | 2B.1 |
| 2B.6 | `2b-6-home.md` | `core` | `lx-snip-core/src/home.rs` (novo), `lib.rs` | 2B.2 |
| 2B.7 | `2b-7-cli.md` | `app` (ou `unit-tests`) | `lx-snippingtool/src/cli.rs` (novo), `main.rs` | 2B.2, 2B.3 |
| 2B.8 | `2b-8-salvar-com-preferencias.md` | `app` | `save_dialog.rs`, `local_clock.rs` (novos), `main.rs`, `overlay.rs` | 2B.1, 2B.3, 2B.7 |
| 2B.9 | `2b-9-fontes-de-imagem.md` | `app` — **não delegar por padrão** | `image_sources.rs` (novo), `main.rs` (só `mod`) | 2B.4 |
| 2B.10 | `2b-10-tela-inicial.md` | `app` — **não delegar por padrão** | `home_view.rs` (novo), `main.rs`, `.desktop` | todas |

Nas tarefas 2B.2, 2B.3 e 2B.4, que só acrescentam `pub mod` ao `lib.rs` e um módulo novo, a ordem
pode mudar.

**A 2B.9 e a 2B.10 formam uma só sessão**, com `--prompt-file` na 2B.10, que manda implementar a
2B.9 primeiro. O motivo: `image_sources.rs` sozinho geraria `dead_code` no binário, e o gate
proíbe `#[allow]`.

As duas dependem de portal, área de transferência e janela reais (AGENTS.md §5). As specs estão
escritas passo a passo para o Qwen, mas o recomendado é o agente principal implementá-las, ou o
Qwen com revisão e o roteiro manual obrigatórios.

## 4. Testes de aceite: o que commitar antes de cada tarefa

| Tarefa | Commitar antes (já escritos neste worktree) |
|---|---|
| 2B.1 | `crates/lx-snip-core/tests/config_2b_tests.rs` **e** o ajuste em `crates/lx-snip-core/tests/settings_tests.rs` (o literal exaustivo de `AppConfig` em `sanitized_keeps_a_valid_config_untouched` ganhou `overlay_opacity: 38`; o restante não mudou) |
| 2B.2 | `crates/lx-snip-core/tests/launch_tests.rs` |
| 2B.3 | `crates/lx-snip-core/tests/save_plan_tests.rs` |
| 2B.4 | `crates/lx-snip-core/tests/import_tests.rs` |
| 2B.5 | `crates/lx-snip-core/tests/prefs_form_tests.rs` |
| 2B.6 | `crates/lx-snip-core/tests/home_tests.rs` |
| 2B.7 | `crates/lx-snippingtool/src/tests/cli_acceptance.rs` (só compila quando `cli.rs` o declarar) |
| 2B.8–2B.10 | sem testes automáticos novos; roteiro manual em cada spec |

Verificação feita ao escrever, num clone temporário e com stubs das assinaturas desta spec:
- todos os arquivos de teste compilam;
- o `clippy --tests` não acusa nada neles;
- `import_tests`, `save_plan_tests` e `cli_acceptance` passaram contra implementações de
  referência descartáveis, o que confirma o comportamento do `image` 0.25 e do `clap` 4 que os
  testes assumem.

## 5. Decisões que dependem do usuário

- **D1 — Gate.** Aplicar o patch da seção 1 (tipo `app`) ou rodar as tarefas do binário como
  `unit-tests`, que não limita o escopo.
- **D2 — `--delay`.** Recusar valores fora de 0/3/5/10 (recomendado, já nos testes) ou aceitar e
  descartar em silêncio.
- **D3 — Relógio.** Usar `date +%z` com UTC no Windows (sem dependência, já especificado) ou
  aprovar `jiff` no binário.
- **D4 — Invocação sem argumentos.** Hoje inicia uma captura. Esta spec só põe `--home` no
  `.desktop` e mantém a invocação sem argumentos como está, por compatibilidade com scripts e
  atalhos. Mudar para abrir a tela inicial é uma linha em `plan_launch`, mas muda testes.

## 6. Riscos da casca GUI que os testes não cobrem

- Fechar a janela, esperar 250 ms e disparar o processo filho é uma corrida. Em máquina lenta, a
  tela inicial pode aparecer na captura congelada, e se o filho falhar ao iniciar a tela inicial
  já fechou: o erro só aparece no log. A spec manda disparar antes de sair e mostrar uma janela
  de erro se `spawn` falhar.
- Portal `FileChooser`:
  - `current_folder` inexistente ou fora do sandbox pode ser ignorado ou recusado;
  - os filtros e a extensão digitada variam entre GNOME e KDE;
  - o URI pode não ser `file://`.
- Colar imagem:
  - no GNOME, a leitura é via XWayland/X11 (CLIPBOARD com `image/png`). Depende da ponte de
    seleção do Mutter e do protocolo INCR para imagens grandes;
  - em wlroots/KDE, via `wl-clipboard-rs` (data-control);
  - Windows fica indisponível nesta etapa: exigiria `unsafe`;
  - nada disso é testável sem desktop.
- Seletor ao vivo (`capture_live.rs`) ignora `overlay_opacity`, e o tema escolhido não muda
  janelas já abertas.
- Sem `fluent`, os textos estão fixos em pt-BR nos módulos novos; o restante da UI continua
  misturando inglês.
- Iced 0.13:
  - `text_input`, `pick_list`, `slider` e `toggler` sem navegação completa por teclado nem
    leitor de tela validados;
  - janela de 720×560 sem rolagem pode cortar o painel de Ajustes em telas pequenas (a spec usa
    `scrollable`).
- `date +%z` depende do `PATH`. Em sessões com `TZ` alterado só para o processo, o resultado
  segue o ambiente herdado, que é o esperado.
- Windows: abrir arquivo, colar e o "Salvar" com preferências ficam indisponíveis ou iguais a
  hoje. Não há build do Windows na máquina para verificar os `cfg`, e a spec exige `cfg`
  simétricos.
