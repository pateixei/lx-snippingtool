# Tarefa 2D.2 — Preferência de idioma em `AppConfig` e nos Ajustes (núcleo)

Pré-requisitos: 2D.1 concluída (`lx_snip_core::i18n::LanguagePreference` existe).
Tipo de tarefa: **`core`**.

Antes de começar, o agente principal commita **junto**:
- `docs/designs/specs/2d-tests/config_language_tests.rs` →
  `crates/lx-snip-core/tests/config_language_tests.rs`;
- o patch `docs/designs/specs/2d-tests/settings_tests_2d2.patch` aplicado em
  `crates/lx-snip-core/tests/settings_tests.rs` (`git apply`). O teste antigo monta um `AppConfig`
  com todos os campos e deixaria de compilar com o campo novo; o patch acrescenta
  `language: LanguagePreference::En` e o `use`. Esse commit é feito com `--allow-protected` pelo
  agente principal; **você não toca em `settings_tests.rs`**.

Arquivos que você pode alterar:
- `crates/lx-snip-core/src/config.rs`;
- `crates/lx-snip-core/src/prefs_form.rs`.

Não toque em testes de `crates/*/tests/*`, em `i18n.rs`, no binário nem em `Cargo.toml`.

Siga o `AGENTS.md` (`//!` com a data do dia, `///` Input/Output e Armazena). Proibido em linhas
novas: `.unwrap()`/`.expect()` fora de testes, `unsafe`, `#[allow(...)]`, `todo!`, `dbg!`.

## Parte A — `config.rs`

1. `use crate::i18n::LanguagePreference;`
2. `AppConfig` ganha, **por último** (depois de `overlay_opacity`):

   ```rust
   /// Idioma da interface; `Auto` (padrão, também para arquivos antigos) segue o sistema.
   pub language: LanguagePreference,
   ```

   A struct já tem `#[serde(default)]`: arquivo sem a chave carrega `Auto`. Valores no TOML:
   `language = "auto" | "pt-BR" | "en"` (vem do `serde` do tipo). Valor desconhecido (`"fr"`) é
   erro de leitura, como os demais enums.
3. `Default for AppConfig`: `language: LanguagePreference::Auto`.
4. `sanitized` **não muda** o idioma (não há valor inválido depois da leitura).
5. O módulo `#[cfg(test)]` de `config.rs` tem dois literais completos de `AppConfig`
   (`save_atomic_round_trip` e `sanitized_fixes_only_the_fields_outside_the_domain`): acrescente
   `language: LanguagePreference::PtBr,` no primeiro e `language: LanguagePreference::En,` no
   segundo. Nada mais nos testes internos.
6. Atualize a doc de `AppConfig` (lista de campos / `Armazena:`) e o `//!` (citar a preferência de
   idioma).

## Parte B — `prefs_form.rs`

1. `use crate::i18n::LanguagePreference;`
2. `SettingsEdit` ganha, **por último**:

   ```rust
   /// Nova preferência de idioma da interface.
   Language(LanguagePreference),
   ```

   Atualize o `Armazena:` do enum.
3. `SettingsDraft::apply`: `SettingsEdit::Language(language) => self.current.language = language,`.
4. `restore_defaults` já usa `AppConfig::default()`: o idioma volta a `Auto` (o teste confere).
5. `//!`: data do dia.

## Bordas que o teste cobre

- Padrão `Auto`; arquivo antigo sem a chave → `Auto` sem perder as outras chaves.
- Leitura de `"pt-BR"`, `"en"`, `"auto"`; `"fr"` é erro.
- Escrita contém `language = "auto"`/`"pt-BR"`/`"en"` e volta igual.
- `sanitized` preserva; `SettingsEdit::Language` muda só o idioma e marca o rascunho alterado.

## Verificação

1. `scripts/quality-gate.sh --task core` (o binário precisa continuar compilando: todos os
   literais de `AppConfig` no binário usam `..AppConfig::default()`; se algum quebrar, pare e
   escale).
2. Todos os testes antigos passam sem alteração (além do patch já aplicado).
