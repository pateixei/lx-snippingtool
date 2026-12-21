# Tarefa 2D.1 — Catálogo central de traduções pt-BR/en (`lx-snip-core::i18n`)

Pré-requisitos: Fase 2, incremento 1 concluído (commit `09254af` ou posterior).
Tipo de tarefa: **`core`** (só `crates/lx-snip-core/`).

Teste de aceite (o agente principal copia e commita antes de começar):
`docs/designs/specs/2d-tests/i18n_tests.rs` → `crates/lx-snip-core/tests/i18n_tests.rs`.

Arquivos que você pode alterar:
- `crates/lx-snip-core/src/i18n.rs` (novo);
- `crates/lx-snip-core/src/lib.rs` (declarar o módulo e citar no `//!`);
- `crates/lx-snip-core/src/home.rs` (só a função nova `recent_items_in` e o novo corpo de
  `recent_items`, Parte D).

Não toque em nenhum teste existente (`crates/*/tests/*`), em `prefs_form.rs`, `config.rs`, no
binário (`crates/lx-snippingtool/`) nem em `Cargo.toml`. **Nenhuma dependência nova** (nada de
`fluent`): o catálogo é um `enum` com `match`.

Siga o `AGENTS.md`:
- `//!` na linha 1 de todo `.rs` alterado ou criado, com `Última alteração:` na data do dia
  (hoje, 2026-12-21; o gate confere a data do dia em que roda);
- `///` com `Input:`/`Output:` em toda função; `///` com `Armazena:` em todo tipo;
- `#![warn(missing_docs)]` vale para o núcleo: documente também cada variante e constante.

Proibido em linhas novas: `.unwrap()`/`.expect()` fora de testes, `unsafe`, `#[allow(...)]`,
`todo!`, `dbg!`. Nenhuma função com mais de 7 parâmetros.

## Parte A — tipos de idioma (`i18n.rs`)

```rust
use serde::{Deserialize, Serialize};
use crate::config::{CaptureMode, ThemePreference, TimingPreference};
use crate::delivery::AfterCapture;
use crate::settings::FileNameError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language { PtBr, En }

impl Language {
    /// Input: `self` | Output: `"pt-BR"` ou `"en"`.
    pub fn code(self) -> &'static str
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LanguagePreference {
    #[default]
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "pt-BR")]
    PtBr,
    #[serde(rename = "en")]
    En,
}

impl LanguagePreference {
    /// Input: `self` e `system` | Output: `system` para `Auto`; `PtBr`/`En` fixos nos demais.
    pub fn resolve(self, system: Language) -> Language
}

/// Preferências de idioma exibidas pelos Ajustes, na ordem de apresentação.
pub const LANGUAGE_CHOICES: [LanguagePreference; 3] =
    [LanguagePreference::Auto, LanguagePreference::PtBr, LanguagePreference::En];
```

## Parte B — catálogo (`i18n.rs`)

`#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] pub enum Msg` com **exatamente** as 66
variantes da tabela, **nesta ordem**, cada uma com `///` próprio. Em `impl Msg`, a constante
`pub const ALL: [Msg; 66]` lista todas, na mesma ordem, sem repetir.

Duas funções privadas `fn pt(msg: Msg) -> &'static str` e `fn en(msg: Msg) -> &'static str`, cada
uma com um `match` exaustivo (sem `_ =>`), devolvendo os textos da tabela **exatamente** como estão
entre crases (acentos, reticências `…`, pontuação final). `{0}` é o marcador de argumento; em
`FileNameUnknownToken` o texto tem `{{0}}` de propósito (a chave literal em volta do marcador) e
também os marcadores literais `{date}`, `{time}` etc., que **não** são trocados.

| # | Variante | pt-BR | en |
|---|---|---|---|
| 1 | `New` | `Novo` | `New` |
| 2 | `Record` | `Gravar` | `Record` |
| 3 | `OpenFile` | `Abrir arquivo` | `Open file` |
| 4 | `Paste` | `Colar` | `Paste` |
| 5 | `History` | `Histórico` | `History` |
| 6 | `Settings` | `Ajustes` | `Settings` |
| 7 | `Recents` | `Recentes` | `Recent` |
| 8 | `RecentsHiddenPrivate` | `Modo privado: recentes ocultos.` | `Private mode: recent snips hidden.` |
| 9 | `NoRecents` | `Nenhuma captura recente.` | `No recent snips.` |
| 10 | `Back` | `Voltar` | `Back` |
| 11 | `RestoreDefaults` | `Restaurar padrões` | `Restore defaults` |
| 12 | `Save` | `Salvar` | `Save` |
| 13 | `DefaultsRestored` | `Padrões restaurados. Clique em Salvar para gravar.` | `Defaults restored. Click Save to keep them.` |
| 14 | `SettingsSaved` | `Ajustes salvos.` | `Settings saved.` |
| 15 | `SaveFailed` | `Não foi possível salvar: {0}` | `Could not save: {0}` |
| 16 | `CaptureTiming` | `Momento da captura` | `Capture timing` |
| 17 | `AfterCapture` | `Depois da captura` | `After capture` |
| 18 | `SaveFolder` | `Pasta de salvamento` | `Save folder` |
| 19 | `FileName` | `Nome do arquivo` | `File name` |
| 20 | `Theme` | `Tema` | `Theme` |
| 21 | `Notifications` | `Notificações` | `Notifications` |
| 22 | `OverlayOpacity` | `Escurecimento do seletor` | `Selection dimming` |
| 23 | `Format` | `Formato` | `Format` |
| 24 | `Quality` | `Qualidade {0}` | `Quality {0}` |
| 25 | `PrivateMode` | `Modo privado` | `Private mode` |
| 26 | `PrivateModeHint` | `Não grava capturas no histórico e oculta recentes. Salvar e copiar continuam disponíveis.` | `Snips are not saved to history and recent snips are hidden. Save and copy still work.` |
| 27 | `Choose` | `Escolher…` | `Choose…` |
| 28 | `UseDefault` | `Usar padrão` | `Use default` |
| 29 | `DefaultSaveDir` | `Padrão (Imagens/Screenshots)` | `Default (Pictures/Screenshots)` |
| 30 | `FileNameExample` | `Exemplo: {0}` | `Example: {0}` |
| 31 | `Language` | `Idioma` | `Language` |
| 32 | `LanguageAuto` | `Automático (do sistema)` | `Automatic (system)` |
| 33 | `LanguagePtBr` | `Português (Brasil)` | `Português (Brasil)` |
| 34 | `LanguageEn` | `English` | `English` |
| 35 | `TimingAuto` | `Automático` | `Automatic` |
| 36 | `TimingFrozen` | `Congelar a tela` | `Freeze the screen` |
| 37 | `TimingLive` | `Ao vivo (experimental)` | `Live (experimental)` |
| 38 | `AfterDefault` | `Padrão do ponto de entrada` | `Entry point default` |
| 39 | `AfterEdit` | `Abrir no editor` | `Open in the editor` |
| 40 | `AfterCopy` | `Copiar` | `Copy` |
| 41 | `AfterCopyEdit` | `Copiar e abrir no editor` | `Copy and open in the editor` |
| 42 | `ThemeSystem` | `Seguir o sistema` | `Follow the system` |
| 43 | `ThemeLight` | `Claro` | `Light` |
| 44 | `ThemeDark` | `Escuro` | `Dark` |
| 45 | `ModeRect` | `Retângulo` | `Rectangle` |
| 46 | `ModeFreeform` | `Forma livre` | `Freeform` |
| 47 | `ModeWindow` | `Janela` | `Window` |
| 48 | `ModeFullscreen` | `Tela inteira` | `Full screen` |
| 49 | `ModeRecord` | `Gravar tela` | `Record screen` |
| 50 | `DelayNone` | `Sem atraso` | `No delay` |
| 51 | `DelaySeconds` | `{0} segundos` | `{0} seconds` |
| 52 | `AgeJustNow` | `agora há pouco` | `just now` |
| 53 | `AgeMinutes` | `há {0} min` | `{0} min ago` |
| 54 | `AgeHours` | `há {0} h` | `{0} h ago` |
| 55 | `AgeOneDay` | `há 1 dia` | `1 day ago` |
| 56 | `AgeDays` | `há {0} dias` | `{0} days ago` |
| 57 | `FileNameEmpty` | `O nome do arquivo ficou vazio.` | `The file name is empty.` |
| 58 | `FileNameUnknownToken` | `Marcador desconhecido: {{0}}. Use {date}, {time}, {year}, {month}, {day}, {hour}, {minute} ou {second}.` | `Unknown placeholder: {{0}}. Use {date}, {time}, {year}, {month}, {day}, {hour}, {minute} or {second}.` |
| 59 | `TipOpenFile` | `Abrir uma imagem PNG ou JPEG (Ctrl+O)` | `Open a PNG or JPEG image (Ctrl+O)` |
| 60 | `TipPaste` | `Colar a imagem da área de transferência (Ctrl+V)` | `Paste the image from the clipboard (Ctrl+V)` |
| 61 | `TipHistory` | `Ver as capturas salvas no histórico` | `Browse the snips saved in history` |
| 62 | `TipSettings` | `Abrir as preferências do aplicativo` | `Open the app preferences` |
| 63 | `TipNew` | `Capturar com o modo e o atraso escolhidos` | `Snip with the chosen mode and delay` |
| 64 | `TipRecord` | `Gravar um vídeo da tela` | `Record a video of the screen` |
| 65 | `DropHint` | `Ou arraste uma imagem PNG ou JPEG para esta janela.` | `Or drop a PNG or JPEG image on this window.` |
| 66 | `UnsupportedFile` | `Formato não suportado (use PNG ou JPEG).` | `Unsupported format (use PNG or JPEG).` |

Funções públicas:

```rust
/// Input: `lang` e `msg` | Output: texto estático (pode conter `{0}`).
pub fn text(lang: Language, msg: Msg) -> &'static str          // PtBr → pt(msg), En → en(msg)

/// Input: `lang`, `msg` e `arg` | Output: o texto com TODAS as ocorrências de `{0}` trocadas por
/// `arg` (`str::replace`); textos sem marcador saem iguais.
pub fn text_with(lang: Language, msg: Msg, arg: &str) -> String
```

## Parte C — detecção de idioma e rótulos (`i18n.rs`)

```rust
/// `value.trim().to_ascii_lowercase()`: vazio → `None`; começa com "pt" → `Some(PtBr)`;
/// qualquer outro valor (inclusive "C" e "POSIX") → `Some(En)`.
pub fn language_from_locale(value: &str) -> Option<Language>

/// Percorre, nesta ordem, "LC_ALL", "LC_MESSAGES" e "LANG": a primeira variável presente cujo
/// `language_from_locale` não é `None` decide. Nenhuma decide → `Language::En`.
/// `LANGUAGE` e `LC_CTYPE` NÃO são consultadas.
pub fn detect_language(get: impl Fn(&str) -> Option<String>) -> Language

/// `detect_language(|name| std::env::var(name).ok())`.
pub fn system_language() -> Language

pub fn mode_text(lang: Language, mode: CaptureMode) -> &'static str
//   Rect→ModeRect, Freeform→ModeFreeform, Window→ModeWindow, Fullscreen→ModeFullscreen, Record→ModeRecord
pub fn timing_text(lang: Language, timing: TimingPreference) -> &'static str
//   Auto→TimingAuto, Frozen→TimingFrozen, Live→TimingLive
pub fn after_text(lang: Language, after: Option<AfterCapture>) -> &'static str
//   None→AfterDefault, Some(Edit)→AfterEdit, Some(Copy)→AfterCopy, Some(CopyEdit)→AfterCopyEdit
pub fn theme_text(lang: Language, theme: ThemePreference) -> &'static str
//   System→ThemeSystem, Light→ThemeLight, Dark→ThemeDark
pub fn language_text(lang: Language, pref: LanguagePreference) -> &'static str
//   Auto→LanguageAuto, PtBr→LanguagePtBr, En→LanguageEn
pub fn delay_text(lang: Language, secs: u8) -> String
//   0 → text(DelayNone); senão text_with(DelaySeconds, secs)
pub fn age_text(lang: Language, age_secs: u64) -> String
//   < 60 → AgeJustNow; < 3_600 → AgeMinutes(age/60); < 86_400 → AgeHours(age/3_600);
//   dias = age/86_400: 1 → AgeOneDay; senão AgeDays(dias)   (divisão inteira, como home::age_label)
pub fn file_name_error_text(lang: Language, err: &FileNameError) -> String
//   Empty → FileNameEmpty; UnknownToken(t) → text_with(FileNameUnknownToken, t)
```

Em pt-BR esses rótulos repetem **exatamente** as funções antigas (`home::mode_label`,
`home::age_label`, `prefs_form::timing_label`, `after_label`, `theme_label`, `delay_label` e
`describe_file_name_error`); o teste compara. **Não altere nem remova** as funções antigas.

Cabeçalho `//!` de `i18n.rs`: Módulo `i18n`; Objetivos "Centralizar, sem dependências novas, as
traduções pt-BR/en da tela inicial e dos Ajustes, detectar o idioma do sistema e resolver a
preferência de idioma"; Principais itens: todos os itens públicos acima.

`lib.rs`: acrescente `pub mod i18n;` (depois de `pub mod home;`) e cite `i18n` em `Objetivos` e
`Principais itens` do `//!`.

## Parte D — recentes no idioma (`home.rs`)

```rust
/// Input: `lang`, `entries`, `now` e `max` | Output: igual a `recent_items`, mas com `label`
/// de `age_text(lang, idade)`; idade = `now.duration_since(created_at)` em segundos, 0 quando no
/// futuro; ordenação estável da mais nova para a mais antiga; no máximo `max` itens.
pub fn recent_items_in(lang: Language, entries: &[SnipEntry], now: SystemTime, max: usize)
    -> Vec<RecentItem>
```

O corpo de `recent_items` passa a ser `recent_items_in(Language::PtBr, entries, now, max)` (a
assinatura e a doc dele não mudam, só acrescente "Equivale a `recent_items_in(Language::PtBr,
...)`"). Importe `crate::i18n::{age_text, Language}`. Atualize o `//!` de `home.rs` (Principais
itens + `recent_items_in`).

## Bordas que o teste cobre

- `Msg::ALL.len() == 66`, sem repetição; todo texto não vazio nos dois idiomas; mesma quantidade
  de `{0}` nos dois; pt ≠ en em todas as chaves exceto `LanguagePtBr` e `LanguageEn`.
- Locale: `"pt_PT"` também é pt-BR; `" pt "` aceita espaços; `""`/`"   "` → `None`.
- Precedência: `LC_ALL` > `LC_MESSAGES` > `LANG`; variável vazia passa para a próxima.
- Rótulos pt-BR = funções antigas; rótulos en conferidos um a um.
- `recent_items_in(Language::PtBr, ..) == recent_items(..)`.

## Verificação

1. `scripts/quality-gate.sh --task core`.
2. Revisor: compare a tabela com `i18n.rs` (o teste confere amostras e a coerência, não cada
   texto).
