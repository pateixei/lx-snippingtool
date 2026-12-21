# Tarefa 2B.1 — opacidade do seletor e tema escuro em `config.rs` (`lx-snip-core`)

Altere **só** `crates/lx-snip-core/src/config.rs`. Atualize o cabeçalho `//!` (principais itens e
`Última alteração: 2026-12-21`). Não mude nenhum `Cargo.toml` e não adicione dependências.
Testes de aceite: `crates/lx-snip-core/tests/config_2b_tests.rs` e
`crates/lx-snip-core/tests/settings_tests.rs` (não altere nenhum dos dois).
Siga o `AGENTS.md`:
- `//!` na linha 1;
- `///` com `Input:`/`Output:` em toda função, inclusive privadas, exceto `#[test]`;
- `///` com `Armazena:` em todo tipo;
- doc em todo item público.

Proibido: `.unwrap()`/`.expect()` fora de `#[cfg(test)]`, `unsafe`, `#[allow(...)]`.

## O que fazer

1. Constantes públicas novas, perto de `DEFAULT_FILE_NAME_PATTERN`:

   ```rust
   /// Opacidade padrão (em %) do escurecimento do seletor congelado.
   pub const DEFAULT_OVERLAY_OPACITY: u8 = 38;
   /// Opacidade máxima (em %) aceita para o escurecimento do seletor.
   pub const MAX_OVERLAY_OPACITY: u8 = 90;
   ```

2. Novo campo em `AppConfig`, **depois de `timing`** (último campo):

   ```rust
   /// Opacidade do escurecimento do seletor congelado, em porcentagem (`0..=MAX_OVERLAY_OPACITY`).
   pub overlay_opacity: u8,
   ```

   - Sem atributo serde próprio: o contêiner já tem `#[serde(default)]`. Arquivo antigo sem a
     chave carrega 38. A chave é gravada sempre (`overlay_opacity = 38` no padrão).
   - `impl Default for AppConfig`: `overlay_opacity: DEFAULT_OVERLAY_OPACITY`.
   - Atualize o `///` de `AppConfig` (lista `Armazena:` e métodos).

3. `sanitized`: acrescente `clean.overlay_opacity = clean.overlay_opacity.min(MAX_OVERLAY_OPACITY);`.
   Nada mais muda, e a função continua idempotente. Atualize o `///` de `sanitized`.

4. Método novo em `impl AppConfig`:

   ```rust
   /// Converte a opacidade em alfa (`0.0..=0.9`), já limitada ao teto.
   /// Input: `&self` | Output: `f32` = `min(overlay_opacity, MAX_OVERLAY_OPACITY) / 100`.
   pub fn overlay_alpha(&self) -> f32 {
       f32::from(self.overlay_opacity.min(MAX_OVERLAY_OPACITY)) / 100.0
   }
   ```

   Faça exatamente essa conta: os testes comparam `f32` com igualdade (`0.38_f32`, `0.9_f32`).

5. Método novo em `ThemePreference`, num novo `impl ThemePreference`:

   ```rust
   /// Decide se a interface usa tema escuro.
   /// Input: `self` e `system_dark` (tema detectado no sistema) | Output: `true` para escuro.
   pub fn resolve_dark(self, system_dark: bool) -> bool
   ```

   `System` → `system_dark`, `Light` → `false`, `Dark` → `true`.

6. Os testes unitários existentes em `config.rs` que constroem `AppConfig` com todos os campos
   (`save_atomic_round_trip` e o teste por volta da linha 475 que usa
   `timing: TimingPreference::Frozen`) não compilam sem o campo novo. Acrescente
   `overlay_opacity: <valor entre 0 e 90>` neles. Não remova nem enfraqueça asserções.

## Verificação

Rode `scripts/quality-gate.sh --task core` ou, um por um, com saída zero:
- `cargo fmt --check`
- `cargo test --workspace`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo doc --workspace --no-deps`

Não altere `crates/lx-snippingtool/` nem os testes de aceite. Se algum teste antigo quebrar, pare
e escale.
