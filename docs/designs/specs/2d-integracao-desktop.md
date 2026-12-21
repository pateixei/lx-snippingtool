# 2D — Fase 2, incremento 2: integração desktop (visão geral)

**21/12/2026.** Item do `docs/designs/plano-implementacao.md` (Fase 2, item 2): atalhos por
capacidade com conflito e desfazer; ícone próprio, tipos MIME realmente decodificados, "Abrir
com", arrastar e soltar, `Ctrl+O` e `Ctrl+V`; compartilhar sem upload; traduções pt-BR/en
centralizadas, foco, nomes acessíveis, contraste, teclado e dicas nos dois frontends.

Este documento orienta o agente principal. Cada tarefa `2d-N-*.md` é autocontida e vai para o
modelo implementador com `--prompt-file docs/designs/specs/2d-N-*.md`.

## 1. Situação atual (base `09254af`)

- **Textos:** misturados. Tela inicial e Ajustes (Iced, `home_view.rs`) em português fixo; editor
  GTK e Iced com "New", "History", "Save", "Copy" em inglês e "Ajustes" em português; menu da
  bandeja em inglês. Nenhum catálogo, nenhuma detecção de idioma.
- **`.desktop`** (`packaging/`): `Exec=lx-snippingtool --home`, sem `%f` nem `MimeType`,
  `Icon=accessories-screenshot`, embora o repositório já tenha um ícone próprio
  (`packaging/io.github.lx_snippingtool.SnippingTool.svg`) que nenhum pacote instala. Nada instala
  o `.desktop` para o usuário (só os pacotes DEB/RPM, em `/usr/share`).
- **`--editor <arquivo>`** usa `image::open`, que abre GIF, BMP, WebP etc., embora "Abrir" e
  "Colar" aceitem só PNG/JPEG (`import::decode_image`, com limites).
- **`--install-shortcut`** (`main.rs::install_gnome_shortcut`) grava às cegas o atalho
  personalizado `.../custom-keybindings/lx-snippingtool/` com `<exe> --mode rect`, trocando o
  comando que estiver lá e sem olhar conflitos; não há como desfazer. O usuário tem esse atalho
  apontando para `~/.local/bin/lx-snippingtool --mode rect --timing live --quick` (rodar o
  `--install-shortcut` atual o sobrescreveria).
- **Tela inicial:** botões "Abrir arquivo" e "Colar" existem; nenhum atalho de teclado nem
  arrastar. **Editores:** não abrem outra imagem.
- **Locale do usuário:** `LANG=en_US.UTF-8` (Ubuntu 26.04, GNOME Wayland), embora o usuário use o
  app em português. Importante para a decisão D1.

## 2. O que entra agora (proposta) e o que fica para depois

Entra (11 tarefas, 4 blocos):

- **(a) i18n central** — catálogo `lx_snip_core::i18n` (66 chaves, pt-BR/en), detecção por
  `LC_ALL`/`LC_MESSAGES`/`LANG`, preferência `language = auto|pt-BR|en` nos Ajustes, tela
  inicial e Ajustes traduzidos, dicas (tooltips) nos botões da tela inicial.
- **(b) "Abrir com", MIME e ícone** — argumento posicional `FILE` (`Exec=... --home %f`),
  `MimeType=image/png;image/jpeg;` (só o que é decodificado), `--editor`/`FILE` recusando outros
  formatos, `--install-desktop`/`--uninstall-desktop` (opt-in e reversível) com o ícone próprio,
  ícone nos pacotes DEB/RPM e nomes pt-BR no `.desktop`.
- **(c) Atalho por capacidade** — GNOME por `gsettings` sem sobrescrever comando personalizado,
  com detecção de conflito (atalhos personalizados e atalhos de captura do GNOME Shell) e
  `--uninstall-shortcut`; KDE e demais: instruções impressas.
- **(d) Teclado e arrastar** — `Ctrl+O`/`Ctrl+V`/soltar na tela inicial; `Ctrl+O`/soltar no
  editor Iced e no editor GTK, abrindo o arquivo em **outro processo** (o editor atual não perde
  nada).

Fica para depois (sugestão: incremento 2E, depois de validar este):

- **Portal `GlobalShortcuts`**: só vale enquanto um processo residente segura a sessão
  (`--tray`), e o registro some quando ele sai; no GNOME o atalho personalizado por `gsettings`
  é permanente e já cobre o caso. Avaliar junto com o modo residente.
- **Compartilhar** (portal `OpenURI.open_file` com escolha de aplicativo, sem upload): precisa de
  um arquivo salvo; encaixa melhor no histórico (Fase 2, item 6) e no "Salvar" do editor.
- **Acessibilidade além das dicas**: o Iced 0.13 não expõe AT-SPI (nomes acessíveis não chegam a
  leitores de tela); no GTK, nomes acessíveis dos botões só com ícone, foco visível, contraste e
  ordem de Tab pedem revisão manual com Orca. Melhor numa tarefa própria com roteiro de teste.
- **Traduzir o editor (GTK e Iced), o histórico, a bandeja e as mensagens de `image_sources.rs`**:
  o GTK recebe strings do Rust (como o plano técnico pede), o que exige um comando novo no
  protocolo JSON. O catálogo desta etapa já serve de base.
- **Ações de bandeja** (ex.: "Ajustes" no menu da bandeja, rótulos traduzidos).
- **`Ctrl+V` no editor**, desfazer no Windows (`--uninstall-shortcut` lá exigiria `unsafe` novo),
  vários arquivos soltos de uma vez, URIs (`%u`), arrastar na tela inicial no Wayland (ver riscos).

## 3. Tarefas (sequenciais)

| Tarefa | Arquivo | Tipo (gate) | Escopo | Teste de aceite (`2d-tests/`) → destino |
|---|---|---|---|---|
| 2D.1 | `2d-1-i18n-catalogo.md` | `core` | `i18n.rs` (novo), `lib.rs`, `home.rs` | `i18n_tests.rs` → `crates/lx-snip-core/tests/` |
| 2D.2 | `2d-2-config-idioma.md` | `core` | `config.rs`, `prefs_form.rs` | `config_language_tests.rs` → `crates/lx-snip-core/tests/` **+ patch** `settings_tests_2d2.patch` (\*) |
| 2D.3 | `2d-3-tela-inicial-traduzida.md` | `app` | `home_view.rs`, 1 braço de `main.rs` | `home_i18n_acceptance.rs` → `crates/lx-snippingtool/src/tests/` (mod em `home_view.rs`) |
| 2D.4 | `2d-4-nucleo-abrir-com.md` | `unit-tests` (\*\*) | `launch.rs` + 1 linha de `cli.rs` | `launch_open_tests.rs` → `crates/lx-snip-core/tests/` |
| 2D.5 | `2d-5-cli-abrir-com.md` | `app` | `cli.rs`, `main.rs`, `.desktop` | `open_with_acceptance.rs` → `src/tests/` (mod em `main.rs`) |
| 2D.6 | `2d-6-nucleo-desktop.md` | `core` | `desktop.rs` (novo), `lib.rs` | `desktop_tests.rs` → `crates/lx-snip-core/tests/` |
| 2D.7 | `2d-7-cli-instalar-desktop.md` | `app` | `cli.rs`, `main.rs`, `Cargo.toml` do binário, `.desktop` | `desktop_install_acceptance.rs` → `src/tests/` (mod em `main.rs`) |
| 2D.8 | `2d-8-nucleo-atalhos.md` | `core` | `shortcuts.rs` (novo), `lib.rs` | `shortcuts_tests.rs` → `crates/lx-snip-core/tests/` |
| 2D.9 | `2d-9-cli-atalho.md` | `app` | `shortcut_setup.rs` (novo), `cli.rs`, `main.rs` | `shortcut_setup_acceptance.rs` → `src/tests/` (mod em `shortcut_setup.rs`) |
| 2D.10 | `2d-10-teclado-arrastar-iced.md` | `app` | `main.rs`, `home_view.rs` | `drop_open_acceptance.rs` → `src/tests/` (mod em `main.rs`) |
| 2D.11 | `2d-11-editor-gtk-abrir-arrastar.md` | `app` | `native_ui_gtk.py` (2 trechos), `native_ui.rs`, 2 braços de `main.rs` | `native_open_acceptance.rs` → `src/tests/` (mod em `native_ui.rs`, só Linux) |

Dependências: 2D.1 → 2D.2 → 2D.3; 2D.4 → 2D.5 → 2D.6 → 2D.7; 2D.8 → 2D.9; 2D.10 precisa de
2D.3 e 2D.4; 2D.11 precisa de 2D.10. Os blocos (c) e (b) são independentes de (a): se o usuário
preferir, 2D.8/2D.9 podem ir primeiro.

(\*) **2D.2 e o teste protegido.** `crates/lx-snip-core/tests/settings_tests.rs` monta um
`AppConfig` com todos os campos (`sanitized_keeps_a_valid_config_untouched`) e deixa de compilar
com o campo `language`. Mesma situação da 2B.1 com `overlay_opacity`. O agente principal aplica
`git apply docs/designs/specs/2d-tests/settings_tests_2d2.patch` e commita junto com o teste de
aceite, usando `--allow-protected` nessa verificação; o modelo não toca no arquivo.

(\*\*) **2D.4 não pode ser `core`.** O campo novo de `LaunchArgs` quebra o literal em
`Cli::launch_args`. A spec manda acrescentar só `open_file: None,` em `cli.rs` (a 2D.5 troca por
`self.file.clone()`), como a 2C.1 fez. O revisor confere que o diff do binário tem só essa linha.

**Como os testes entram:** copie e commite os testes **da tarefa corrente** logo antes de
iniciá-la (testes de tarefas futuras não compilam e reprovariam `cargo test`/`clippy
--all-targets`). Testes do núcleo vão para `crates/lx-snip-core/tests/` e compilam sozinhos. Testes
do binário vão para `crates/lx-snippingtool/src/tests/`; a declaração `#[cfg(test)] #[path =
"tests/..."] mod ...;` é escrita pelo modelo (texto exato em cada spec).

**Data do `//!`:** o gate exige `Última alteração: <data do dia em que roda>`. As specs dizem
"data do dia (hoje, 2026-12-21)"; se uma tarefa rodar em outro dia, vale a data desse dia.

## 4. Validação feita nesta especificação

Num `git worktree` descartável (fora do repositório, já removido), uma implementação de
referência das 11 tarefas compilou e passou nos 11 testes de aceite (82 testes novos) e em toda a
suíte (396 testes, antes 314), com `cargo fmt --check`, `clippy --locked --all-targets -D
warnings` e `cargo doc` limpos, e `scripts/quality-gate.sh --task general --allow-protected`
aprovado (o `--allow-protected` só por causa do patch da 2D.2). Os arquivos de teste passaram por
`rustfmt --check`. Também conferido:
- o `.desktop` gerado e o do pacote passam em `desktop-file-validate` (só o aviso antigo de duas
  categorias principais, `Utility;Graphics;`);
- `--install-desktop`/`--uninstall-desktop` com `XDG_DATA_HOME` temporário instalam e removem os
  dois arquivos;
- `Gtk.DropTarget.new(Gio.File, Gdk.DragAction.COPY)` existe no PyGObject instalado;
- o `--install-shortcut` novo **não** foi executado no GNOME real (gravaria nas configurações do
  usuário): o comportamento contra `gsettings` está coberto por um `gsettings` falso nos testes.

O diff da referência (sem os testes) ficou em
`/tmp/claude-1000/s/695488884314/scratchpad/2d-referencia.patch` (2.758 linhas), só para
consulta na revisão; o diretório temporário pode ser limpo pelo sistema. Não entregue esse
patch ao modelo.

## 5. Decisões que dependem do usuário

1. **D1 — Idioma padrão.** Proposto: `language = "auto"`, seguindo `LC_ALL` > `LC_MESSAGES` >
   `LANG` (`pt*` → pt-BR; o resto → inglês). Com o `LANG=en_US.UTF-8` do usuário, a tela inicial
   e os Ajustes **passam a aparecer em inglês** até ele escolher "Português (Brasil)" em Ajustes >
   Idioma (uma vez; fica em `config.toml`). Alternativa: padrão fixo pt-BR (o app nasceu em
   português), com "Automático" como opção. "Restaurar padrões" volta ao padrão escolhido aqui.
2. **D2 — Sem dependência nova.** Proposto: catálogo em Rust (`enum Msg` + `match`), e não
   `fluent-bundle`/`unic-langid` como sugeria o plano técnico. O compilador garante que toda chave
   tem os dois idiomas; plural e formatação ricos não são necessários agora.
3. **D3 — Comando gravado por `--install-shortcut`.** Proposto: manter `<exe> --mode rect` (o de
   hoje). O do usuário (`--mode rect --timing live --quick`) **nunca** é sobrescrito: o comando
   novo responde "Kept your customized shortcut". Alternativa: gravar `--mode rect --quick` (o
   plano técnico diz que o atalho usa `--quick`), o que muda o comportamento para quem instalar do
   zero.
4. **D4 — Abrir outro arquivo a partir do editor** (`Ctrl+O`/soltar). Proposto: em outra janela
   (outro processo), sem tocar na atual. Alternativa: substituir a imagem, o que perderia
   anotações não salvas (o plano proíbe na Fase 2, item 6) ou exigiria um diálogo de confirmação.
5. **D5 — `Ctrl+V` no editor.** Proposto: fica para depois. Alternativa nesta etapa: abrir a
   imagem colada em outra janela (`--editor -` pela entrada padrão), parecido com D4.

## 6. Roteiro manual (GNOME Wayland), por tarefa

Antes de tudo, faça um backup reversível dos atalhos:
`dconf dump /org/gnome/settings-daemon/plugins/media-keys/ > ~/atalhos-gnome.ini`
(restaurar: `dconf load /org/gnome/settings-daemon/plugins/media-keys/ < ~/atalhos-gnome.ini`).
Lembre que o atalho `Ctrl+Shift+S` e o lançador usam a cópia em `~/.local/bin`: para testar
fora do `cargo run`, reinstale a cópia (memória do projeto).

- **2D.1/2D.2** (sem interface): `cargo test -p lx-snip-core --test i18n_tests --test
  config_language_tests`.
- **2D.3:** `cargo run -- --home`. Com `LANG=en_US.UTF-8`, textos em inglês (se D1 = auto).
  Ajustes > Language > Português (Brasil) > Save: textos mudam para português na hora; fechar e
  reabrir mantém. Passar o mouse sobre Novo/Gravar/Abrir/Colar/Histórico/Ajustes mostra a dica.
  No Wayland **não** aparece "arraste uma imagem" (o Iced não recebe arquivos lá); com
  `WAYLAND_DISPLAY= cargo run -- --home` (XWayland) aparece. `LANG=pt_BR.UTF-8 cargo run --
  --home` com idioma "Automático" fica em português. Recentes com "há N min"/"N min ago".
- **2D.4/2D.5:** `cargo run -- foto.jpg` e `cargo run -- --home foto.png` abrem o editor;
  `cargo run -- imagem.gif` mostra erro ("failed to open ...: unsupported or corrupt image");
  `cargo run -- --mode rect foto.png` sai com "a file to open cannot be combined with --mode".
- **2D.6/2D.7:** `~/.local/bin/lx-snippingtool --install-desktop` (use a cópia instalada: o
  `Exec` do lançador aponta para o executável que rodou o comando). Conferir: o app aparece no
  menu com o ícone próprio e o nome "Snipping Tool" ("Ferramenta de Captura" numa sessão em
  pt_BR); botão direito no ícone mostra "New Snip", "Snip History" e "Settings" (em pt_BR: "Nova
  captura", "Histórico de capturas" e "Ajustes"); no Arquivos (Nautilus), botão direito num PNG >
  "Abrir com..." lista o app e abre a imagem no editor; num GIF ele não aparece. Depois
  `~/.local/bin/lx-snippingtool --uninstall-desktop`: os dois arquivos somem, o menu volta ao que
  era (pode levar alguns segundos). Se o ícone não aparecer, sair e entrar na sessão.
- **2D.8/2D.9:** `~/.local/bin/lx-snippingtool --install-shortcut` → deve responder "Kept your
  customized shortcut -> /home/.../lx-snippingtool --mode rect --timing live --quick" e nada
  muda (`gsettings get org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/lx-snippingtool/ command`
  igual antes e depois). Teste completo (opcional, com o backup acima): `--uninstall-shortcut`
  (informa o comando removido; `Ctrl+Shift+S` deixa de funcionar), `--install-shortcut` (grava
  `--mode rect`; `Ctrl+Shift+S` volta), e restaure o seu com `dconf load`. Conflito: crie em
  Configurações > Teclado um atalho personalizado qualquer com `Ctrl+Shift+S`, rode
  `--uninstall-shortcut` e `--install-shortcut`: deve responder "already used by ..." com código 1
  sem gravar. `XDG_CURRENT_DESKTOP=KDE lx-snippingtool --install-shortcut` só imprime instruções.
- **2D.10:** na tela inicial (`cargo run -- --home`), `Ctrl+O` abre o seletor e `Ctrl+V` cola
  (com uma imagem copiada); com os Ajustes abertos, `Ctrl+V` num campo de texto cola texto e não
  abre imagem. Editor Iced: `XDG_CURRENT_DESKTOP=KDE WAYLAND_DISPLAY= cargo run -- foto.png`
  (o `KDE` desliga o editor GTK; o `WAYLAND_DISPLAY` vazio usa XWayland, onde o Iced recebe
  arquivos soltos): `Ctrl+O` abre o arquivo escolhido em **outra** janela, mantendo a atual;
  soltar um PNG abre outra janela; soltar um GIF mostra o aviso na barra de status.
- **2D.11:** no editor GTK (o padrão no GNOME), `Ctrl+O` abre o seletor e o arquivo escolhido
  abre em outra janela; arrastar um PNG do Nautilus para o editor abre outra janela; arrastar um
  PDF mostra "Formato não suportado (use PNG ou JPEG)." (ou em inglês) na barra de status; o
  editor original continua com as anotações.

## 7. Riscos

- **Arrastar na tela inicial não funciona no GNOME Wayland.** O `winit` 0.30 (Iced 0.13) só
  entrega arquivos soltos no X11, no Windows e no macOS. A spec esconde o convite "arraste" no
  Wayland e mantém o código (funciona no X11/Windows). No editor GTK (o padrão no GNOME) o
  arrastar funciona. Solução definitiva: tela inicial em GTK, como editor e histórico, ou Iced com
  `winit` mais novo.
- **Idioma (D1):** com `auto`, o usuário verá a tela inicial em inglês até trocar nos Ajustes.
- **Mistura de idiomas** até o editor, o histórico e a bandeja serem traduzidos (fora desta
  etapa): tela inicial em um idioma, editor com rótulos mistos.
- **Lançador do usuário x do pacote:** o `.desktop` em `~/.local/share/applications` tem o mesmo
  ID do pacote e o esconde enquanto existir (intencional; `--uninstall-desktop` desfaz).
  `update-desktop-database` regenera `mimeinfo.cache` nessa pasta (inofensivo). Não se define app
  padrão para PNG/JPEG (`xdg-mime default` não é chamado).
- **Caminho no `Exec`:** é o executável que rodou `--install-desktop`. Rodar de `target/debug`
  faz o menu apontar para o build de desenvolvimento. Caminhos com `"`, `$`, `%`, `\`, `'` ou
  `` ` `` são recusados (sem escape complexo).
- **Escrita real no `gsettings` não testada no GNOME:** os valores agora vão como strings
  GVariant (`'...'`, com escape), não crus como antes. Coberto por testes com `gsettings` falso e
  pelo roteiro opcional acima (com backup).
- **Conflitos não detectados:** só são conferidos os atalhos personalizados e quatro atalhos de
  captura do GNOME Shell; atalhos de outros esquemas (janelas, aplicativos) não. O GNOME aceita
  dois atalhos iguais e um deles simplesmente não dispara.
- **Nomes de arquivo não UTF-8** soltos no editor GTK: o JSON do Python não os representa, e o
  evento é ignorado.
- **Windows:** `FILE` posicional, `--install-desktop` (sai com erro, só Linux) e
  `--uninstall-shortcut` (sai com erro) não foram testados lá; `spawn_capture` genérico compila
  igual.
- **`main.rs`** ganha ~150 linhas (já tem ~3.950); o grosso da lógica nova fica no núcleo
  (`i18n`, `desktop`, `shortcuts`) e em `shortcut_setup.rs`.
