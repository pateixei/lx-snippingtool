# Tarefa 2D.3 — Tela inicial e Ajustes traduzidos, seletor de idioma e dicas (`home_view.rs`)

Pré-requisitos: 2D.1 e 2D.2 concluídas.
Tipo de tarefa: **`app`**.

Teste de aceite (o agente principal copia e commita antes):
`docs/designs/specs/2d-tests/home_i18n_acceptance.rs` →
`crates/lx-snippingtool/src/tests/home_i18n_acceptance.rs`. **Você** acrescenta no fim de
`home_view.rs`, depois do bloco de `home_settings_acceptance`:

```rust
#[cfg(test)]
#[path = "tests/home_i18n_acceptance.rs"]
mod home_i18n_acceptance;
```

Arquivos que você pode alterar:
- `crates/lx-snippingtool/src/home_view.rs`;
- `crates/lx-snippingtool/src/main.rs` (só a Parte C).

Não toque em `src/tests/*` existentes, em `editor.rs`, `native_ui*.{rs,py}`, `image_sources.rs`,
no núcleo nem em `Cargo.toml`. As mensagens de erro de `image_sources.rs` (abrir/colar) continuam
em português: ficam para depois.

Siga o `AGENTS.md`. Proibido em linhas novas: `.unwrap()`/`.expect()` fora de testes, `unsafe`,
`#[allow(...)]`, `todo!`, `dbg!`; nenhuma função com mais de 7 parâmetros.

## Parte A — idioma em `HomeScreen`

1. Imports:

   ```rust
   use lx_snip_core::i18n::{
       after_text, delay_text, file_name_error_text, language_text, mode_text, system_language,
       text as tr, text_with, theme_text, timing_text, Language, LanguagePreference, Msg,
       LANGUAGE_CHOICES,
   };
   ```

   Remova do import de `lx_snip_core::home` o `mode_label` e, do de `prefs_form`, `after_label`,
   `delay_label`, `describe_file_name_error`, `theme_label` e `timing_label` (mantenha
   `format_label`, que é igual nos dois idiomas). Acrescente `tooltip` ao `use iced::widget::{..}`.
2. Apague as constantes `DEFAULT_SAVE_DIR_LABEL` e `PRIVATE_HINT` (viram `Msg::DefaultSaveDir` e
   `Msg::PrivateModeHint`).
3. Campo novo, por último: `lang: Language` (`/// Idioma efetivo dos textos da janela.`), privado.
   Atualize `Armazena:`.
4. `HomeScreen::new`: `lang: config.language.resolve(system_language())`. A assinatura não muda.
5. Método novo, logo antes de `update`:

   ```rust
   /// Devolve o idioma efetivo dos textos da janela.
   /// Input: `&self` | Output: `Language` resolvida de `AppConfig::language` e do sistema.
   pub fn language(&self) -> Language
   ```

6. O idioma **só muda depois de gravar**: em `update_settings_saved`, no `Ok(config)`, depois de
   `self.home.config_changed(&config);`, faça `self.lang = config.language.resolve(system_language());`
   e só então monte a mensagem `Msg::SettingsSaved` (já no idioma novo). Editar o seletor de
   idioma (`SettingsEdit::Language`) não muda `self.lang`.

## Parte B — todos os textos pelo catálogo

Troque cada texto fixo pelo catálogo (`tr(self.lang, Msg::X)` ou `text_with(...)`):

| Onde | Antes | Depois |
|---|---|---|
| `update_save_settings` | `describe_file_name_error(&err)` | `file_name_error_text(self.lang, &err)` |
| `update_restore_defaults` | "Padrões restaurados…" | `Msg::DefaultsRestored` |
| `update_settings_saved` Ok | "Ajustes salvos." | `Msg::SettingsSaved` |
| `update_settings_saved` Err | `format!("Não foi possível salvar: {err}")` | `text_with(self.lang, Msg::SaveFailed, &err)` |
| `refresh_preview` | `describe_file_name_error(&e)` | `file_name_error_text(self.lang, &e)` |
| `action_row` | `mode_label`, `delay_label`, "Novo", "Gravar" | `mode_text(lang, ..)`, `delay_text(lang, ..)`, `Msg::New`, `Msg::Record` |
| `import_row` | "Abrir arquivo", "Colar", "Histórico", "Ajustes" | `Msg::OpenFile`, `Msg::Paste`, `Msg::History`, `Msg::Settings` |
| `recent_list` | "Recentes", "Modo privado: recentes ocultos.", "Nenhuma captura recente." | `Msg::Recents`, `Msg::RecentsHiddenPrivate`, `Msg::NoRecents` |
| `settings_panel` | rótulos das linhas | `Msg::CaptureTiming`, `AfterCapture`, `SaveFolder`, `FileName`, `Theme`, `Notifications` |
| `timing_picker`/`after_picker`/`theme_picker` | `timing_label`/`after_label`/`theme_label` | `timing_text`/`after_text`/`theme_text` com `lang` |
| `overlay_row` | "Escurecimento do seletor" | `Msg::OverlayOpacity` |
| `format_row` | "Formato", `format!("Qualidade {}", q)` | `Msg::Format`, `text_with(self.lang, Msg::Quality, &q.to_string())` |
| `private_row` | "Modo privado", `PRIVATE_HINT` | `Msg::PrivateMode`, `Msg::PrivateModeHint` |
| `save_dir_row` | `DEFAULT_SAVE_DIR_LABEL`, "Escolher…", "Usar padrão" | `Msg::DefaultSaveDir`, `Msg::Choose`, `Msg::UseDefault` |
| `file_name_row` | `format!("Exemplo: {name}")` | `text_with(self.lang, Msg::FileNameExample, name)` |
| `settings_footer` | "Salvar", "Restaurar padrões", "Voltar" | `Msg::Save`, `Msg::RestoreDefaults`, `Msg::Back` |

O marcador do campo de nome (`"Snip_{date}_{time}"`) não é texto traduzível: fica. Para os
`choices(...)`, passe um fecho: `choices(TIMING_CHOICES, |t| timing_text(lang, t))` (com
`let lang = self.lang;` antes). O teste confere que nenhum dos textos antigos sobra no código
(comentários não contam) e que as funções antigas de rótulo não são mais usadas.

Novidades na tela:

1. **Seletor de idioma** nos Ajustes, logo depois da linha "Tema":
   `setting_row(tr(lang, Msg::Language), self.language_picker(current))`, com

   ```rust
   /// Monta a lista suspensa de preferências de idioma.
   /// Input: `current` com as preferências exibidas | Output: `Element` com o `pick_list`.
   fn language_picker(&self, current: &AppConfig) -> Element<'_, HomeViewMessage>
   ```

   igual a `theme_picker`, com `LANGUAGE_CHOICES`, `language_text(lang, ..)` e
   `HomeViewMessage::Edit(SettingsEdit::Language(choice.value))`.
2. **Dicas** (tooltip abaixo do botão) em Novo, Gravar, Abrir arquivo, Colar, Histórico e Ajustes,
   com `Msg::TipNew`, `TipRecord`, `TipOpenFile`, `TipPaste`, `TipHistory` e `TipSettings`. Função
   livre nova, antes de `setting_row`:

   ```rust
   /// Envolve um botão com a dica exibida ao passar o mouse, abaixo dele.
   /// Input: `content` (o botão) e `tip` com o texto da dica | Output: `Element` com o `tooltip`.
   fn with_tip<'a>(
       content: impl Into<Element<'a, HomeViewMessage>>,
       tip: &'a str,
   ) -> Element<'a, HomeViewMessage> {
       tooltip(
           content,
           container(text(tip).size(12)).padding(6).style(container::rounded_box),
           tooltip::Position::Bottom,
       )
       .into()
   }
   ```

   Uso: `with_tip(action_button(tr(lang, Msg::New), HomeMessage::New), tr(lang, Msg::TipNew))`.
3. **Convite para arrastar**, só onde o arrastar funciona. O `winit` 0.30 (usado pelo Iced 0.13)
   só entrega arquivos soltos no X11, no Windows e no macOS; no Wayland, nunca. Função livre nova,
   antes de `with_tip`:

   ```rust
   /// Diz se a janela Iced recebe arquivos soltos: o `winit` 0.30 só entrega `FileDropped` no X11,
   /// no Windows e no macOS, não no Wayland.
   /// Input: nenhum | Output: `false` no Linux com `WAYLAND_DISPLAY` definido; `true` nos demais.
   fn drop_supported() -> bool {
       !(cfg!(target_os = "linux") && std::env::var_os("WAYLAND_DISPLAY").is_some())
   }
   ```

   Em `home_panel`, depois de `.push(self.import_row())` (fechando a cadeia ali):

   ```rust
   if drop_supported() {
       panel = panel.push(text(tr(self.lang, Msg::DropHint)).size(12));
   }
   ```

   e só então a lista de recentes e a mensagem, como antes. (O arrastar em si entra na 2D.10.)

As funções `action_button`, `panel_button`, `panel_button_maybe`, `import_button` e `setting_row`
já recebem `&'a str`: `tr(..)` devolve `&'static str`, então servem sem mudança.

## Parte C — recentes no idioma (`main.rs`)

Em `main()`, no `match &launch_plan.intent` que monta `initial_phase`, troque os dois braços
`LaunchIntent::Home => {..}` e `LaunchIntent::Settings => {..}` por um só:

```rust
LaunchIntent::Home | LaunchIntent::Settings => {
    let mut screen = HomeScreen::new(&config, launch_plan.private_override, Vec::new());
    let entries = store.list().unwrap_or_default();
    screen.home.set_recents(recent_items_in(
        screen.language(),
        &entries,
        std::time::SystemTime::now(),
        MAX_RECENTS,
    ));
    if launch_plan.intent == LaunchIntent::Settings {
        screen = screen.with_settings_open(&home_stamp());
    }
    AppPhase::Home(Box::new(screen))
}
```

e o import `use lx_snip_core::home::{recent_items, MAX_RECENTS};` vira
`use lx_snip_core::home::{recent_items_in, MAX_RECENTS};`. Nenhuma outra mudança em `main.rs`.
Atualize a data do `//!` de `main.rs` e de `home_view.rs` (e cite em `Objetivos` de `home_view.rs`
"textos pelo catálogo `lx_snip_core::i18n`, seletor de idioma e dicas").

## Bordas que o teste cobre

- `language()` segue `AppConfig::language` fixo (`PtBr`/`En`).
- Mensagens do painel (restaurar, salvar, falha, nome inválido) no idioma.
- Editar o idioma não muda `language()`; gravar muda, e a mensagem "salvo" já sai no idioma novo.
- Código sem os textos antigos; usa catálogo, `tooltip(`, as seis dicas, `DropHint`, o seletor.

## Verificação

1. `scripts/quality-gate.sh --task app`.
2. Roteiro manual (GNOME): ver `2d-integracao-desktop.md`, seção 6, item 2D.3.
