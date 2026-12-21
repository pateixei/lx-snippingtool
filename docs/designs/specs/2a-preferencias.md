# Tarefa 2A.1 — preferências da Fase 2, precedência e nome de arquivo (`lx-snip-core`)

Altere só `crates/lx-snip-core/src/config.rs`, `crates/lx-snip-core/src/lib.rs` e crie
`crates/lx-snip-core/src/settings.rs`. Atualize os cabeçalhos `//!` (data `2026-12-21`).
Não mude nenhum `Cargo.toml` e não adicione dependências (nada de `chrono`).
Testes de aceite: `crates/lx-snip-core/tests/settings_tests.rs` (não altere).
Siga o `AGENTS.md`: `//!` na linha 1, `///` com `Input:`/`Output:` em toda função (inclusive
privadas, exceto `#[test]`), `///` com `Armazena:` em todo tipo e doc em todo item público
(variantes e campos inclusive). Nenhum `.unwrap()`/`.expect()` fora de `#[cfg(test)]`.

Só lógica pura: nada de UI, relógio, variáveis de ambiente ou acesso a disco em `settings.rs`.

## Parte A — `config.rs`

1. Constantes e função públicas novas:

   ```rust
   /// Padrão inicial do nome de arquivo das capturas salvas.
   pub const DEFAULT_FILE_NAME_PATTERN: &str = "Snip_{date}_{time}";
   /// Atrasos aceitos, em segundos.
   pub const VALID_DELAY_SECS: [u8; 4] = [0, 3, 5, 10];
   /// Indica se `secs` é um atraso aceito (`0`, `3`, `5` ou `10`).
   pub fn is_valid_delay(secs: u8) -> bool;
   ```

   A qualidade JPEG padrão reutiliza `crate::export::DEFAULT_JPEG_QUALITY` (vale `90`);
   não crie outra constante com o mesmo valor.

2. Três enums novos, todos com
   `#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]` e
   `#[serde(rename_all = "kebab-case")]`:

   ```rust
   pub enum ImageFormat { #[default] Png, Jpeg }               // "png", "jpeg"
   pub enum ThemePreference { #[default] System, Light, Dark } // "system", "light", "dark"
   pub enum TimingPreference { #[default] Auto, Frozen, Live } // "auto", "frozen", "live"
   ```

   Valor desconhecido no TOML (ex.: `theme = "blue"`, `timing = "Frozen"`) é erro de leitura
   (`ConfigError::Parse`), como já acontece com os demais campos.

3. Métodos de `ImageFormat`:

   ```rust
   impl ImageFormat {
       /// Extensão sem ponto: `Png` -> "png", `Jpeg` -> "jpg".
       pub fn extension(self) -> &'static str;
       /// `Png` -> `ExportFormat::Png` (ignora a qualidade);
       /// `Jpeg` -> `ExportFormat::Jpeg { quality: jpeg_quality.clamp(1, 100) }`.
       pub fn to_export(self, jpeg_quality: u8) -> crate::export::ExportFormat;
   }
   ```

4. Conversão para o contrato de captura (sem alterar `capture.rs`):

   ```rust
   impl From<TimingPreference> for crate::capture::CaptureTiming {
       // Auto -> Auto, Frozen -> Frozen, Live -> Live
       fn from(value: TimingPreference) -> Self;
   }
   ```

5. `AppConfig` ganha exatamente estes sete campos, depois de `notify`, nesta ordem
   (a struct continua com `#[serde(default)]` no contêiner e `derive(Debug, Clone, PartialEq,
   Eq, Serialize, Deserialize)`; os nomes das chaves TOML são os nomes dos campos, em
   `snake_case`, como os campos existentes):

   | Campo | Tipo | Padrão | Observação |
   |---|---|---|---|
   | `save_dir` | `Option<PathBuf>` | `None` | `#[serde(default, skip_serializing_if = "Option::is_none")]`: não é gravado quando `None` |
   | `file_name_pattern` | `String` | `DEFAULT_FILE_NAME_PATTERN.to_string()` | |
   | `image_format` | `ImageFormat` | `ImageFormat::Png` | |
   | `jpeg_quality` | `u8` | `crate::export::DEFAULT_JPEG_QUALITY` (90) | |
   | `theme` | `ThemePreference` | `ThemePreference::System` | |
   | `private_mode` | `bool` | `false` | |
   | `timing` | `TimingPreference` | `TimingPreference::Auto` | |

   Atualize `impl Default for AppConfig` com esses valores. Os campos e padrões existentes não
   mudam. Arquivos antigos, sem as chaves novas, carregam com os padrões acima e mantêm os
   valores já gravados. Gravar `AppConfig::default()` produz `file_name_pattern`,
   `image_format = "png"`, `jpeg_quality = 90`, `theme = "system"`, `private_mode = false` e
   `timing = "auto"`, mas **não** produz a chave `save_dir`. "Restaurar padrões" é gravar
   `AppConfig::default()` com `save_atomic_to`; não crie função extra para isso.

6. Métodos novos de `AppConfig`:

   ```rust
   impl AppConfig {
       /// Corrige valores fora do domínio sem tocar nos demais campos.
       pub fn sanitized(self) -> AppConfig;
       /// Formato de exportação: `self.image_format.to_export(self.jpeg_quality)`.
       pub fn export_format(&self) -> crate::export::ExportFormat;
   }
   ```

   Regras de `sanitized`, aplicadas campo a campo (todos os outros campos saem iguais):
   - `default_delay_secs`: se `!is_valid_delay(v)`, vira `0`.
   - `jpeg_quality`: `v.clamp(1, 100)` (`0` -> `1`; `101..=255` -> `100`).
   - `file_name_pattern`: se `v.trim().is_empty()`, vira `DEFAULT_FILE_NAME_PATTERN`;
     caso contrário fica **exatamente** como está (não apare, não valide tokens).
   - `save_dir`: `Some(p)` com `p.as_os_str().is_empty()` vira `None`; outro `Some` fica igual
     (caminhos relativos não são alterados).
   - `history_max_items`: **não muda**, nem quando é `0`. Comportamento atual documentado no
     `///` do campo: com `0`, `SnipStore::prune` apaga todas as entradas, inclusive a recém
     salva por `save_png`, ou seja, o histórico fica efetivamente vazio.
   - `sanitized` é idempotente: `c.sanitized().sanitized() == c.sanitized()`.

7. Ajuste os testes unitários existentes em `config.rs` que constroem `AppConfig` por inteiro
   (`save_atomic_round_trip`) incluindo os campos novos, sem remover nem enfraquecer nenhuma
   asserção. Atualize o `///` de `AppConfig` (lista `Armazena:` e métodos) e o cabeçalho `//!`
   (principais itens).

## Parte B — `settings.rs` (novo) e `lib.rs`

8. Em `lib.rs`, adicione `pub mod settings;` (ordem alfabética, depois de `scene`) e inclua
   `settings` no cabeçalho `//!` (objetivos e principais itens).

9. Imports esperados em `settings.rs`:
   `use std::path::{Path, PathBuf};`, `use thiserror::Error;`,
   `use crate::config::{is_valid_delay, AppConfig, CaptureMode, ImageFormat, TimingPreference};`,
   `use crate::delivery::{AfterCapture, EntryPoint};`.

### Precedência de lançamento (CLI > ponto de entrada > preferências > padrão)

10. Tipos, todos com `#[derive(Debug, Clone, Copy, PartialEq, Eq)]`; os dois primeiros também
    com `Default` (todos os campos `None`, `origin` = `EntryPoint::Window`):

    ```rust
    pub struct LaunchOverrides {          // o que veio da linha de comando
        pub mode: Option<CaptureMode>,
        pub delay_secs: Option<u8>,
        pub timing: Option<TimingPreference>,
        pub after: Option<AfterCapture>,
        pub private: Option<bool>,
    }

    pub struct EntryDefaults {            // padrões do ponto de entrada (menu, atalho, botão)
        pub origin: EntryPoint,
        pub mode: Option<CaptureMode>,
        pub delay_secs: Option<u8>,
        pub timing: Option<TimingPreference>,
        pub after: Option<AfterCapture>,
    }

    pub struct LaunchSettings {           // resultado resolvido
        pub origin: EntryPoint,
        pub mode: CaptureMode,
        pub delay_secs: u8,
        pub timing: TimingPreference,
        pub after: Option<AfterCapture>,
        pub private: bool,
    }

    pub fn resolve_launch(
        cli: &LaunchOverrides,
        entry: &EntryDefaults,
        prefs: &AppConfig,
    ) -> LaunchSettings;
    ```

11. Regras de `resolve_launch` (sem E/S, não chama `sanitized`):
    - `origin` = `entry.origin`.
    - `mode` = `cli.mode`, senão `entry.mode`, senão `prefs.default_mode`.
    - `delay_secs` = o primeiro valor **válido** (`is_valid_delay`) na ordem `cli.delay_secs`,
      `entry.delay_secs`, `Some(prefs.default_delay_secs)`; um valor inválido é ignorado
      naquele nível e cai para o próximo; se nenhum for válido, `0`. `Some(0)` é válido e
      vence os níveis abaixo.
    - `timing` = `cli.timing`, senão `entry.timing`, senão `prefs.timing`.
    - `after` = `cli.after`, senão `entry.after`, senão `prefs.after_capture` **somente se**
      `entry.origin == EntryPoint::Window`; caso contrário `None`. (Igual ao
      `delivery_plan` atual: a captura rápida não herda o destino salvo, para atalho e menu
      seguirem destinos independentes.)
    - `private` = `cli.private`, senão `prefs.private_mode`. (O ponto de entrada não decide
      privacidade.)

### Nome de arquivo

12. Tipos e constante:

    ```rust
    /// Limite de caracteres (`char`, não bytes) do nome sem extensão.
    pub const MAX_FILE_NAME_CHARS: usize = 120;

    /// Data e hora locais já decompostas, fornecidas pelo chamador (sem relógio aqui).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Stamp {
        pub year: u16,
        pub month: u8,
        pub day: u8,
        pub hour: u8,
        pub minute: u8,
        pub second: u8,
    }

    #[derive(Debug, Clone, PartialEq, Eq, Error)]
    pub enum FileNameError {
        /// Token entre chaves que não é reconhecido; guarda o texto entre `{` e `}`.
        #[error("unknown file name token: {{{0}}}")]
        UnknownToken(String),
        /// O nome ficou vazio depois do saneamento.
        #[error("file name is empty")]
        Empty,
    }

    pub fn render_file_name(pattern: &str, stamp: &Stamp) -> Result<String, FileNameError>;
    pub fn file_name_with_extension(
        pattern: &str,
        stamp: &Stamp,
        format: ImageFormat,
    ) -> Result<String, FileNameError>;
    ```

    `Stamp` não é validado: os números são formatados como vierem.
    Mensagens exatas: `UnknownToken("foo")` -> `unknown file name token: {foo}`;
    `Empty` -> `file name is empty`.

13. `render_file_name`, passo a passo:
    1. **Expansão.** Percorra `pattern` da esquerda para a direita. Ao achar `{`, procure o
       próximo `}` depois dele:
       - se não houver `}`, o `{` e todo o resto são texto literal;
       - se houver, o nome é o texto entre eles (pode ser vazio ou conter `{`); se o nome for
         um token conhecido, substitua; senão retorne `Err(UnknownToken(nome))` imediatamente.
       Um `}` fora de token é texto literal. Tokens (sensíveis a maiúsculas, sem espaços):

       | Token | Saída | Formato |
       |---|---|---|
       | `{date}` | `AAAA-MM-DD` | `format!("{:04}-{:02}-{:02}", year, month, day)` |
       | `{time}` | `HH-MM-SS` | `format!("{:02}-{:02}-{:02}", hour, minute, second)` |
       | `{year}` | `AAAA` | `{:04}` |
       | `{month}` `{day}` `{hour}` `{minute}` `{second}` | 2 dígitos | `{:02}` |

       Exemplos: `"a{}b"` -> `UnknownToken("")`; `"{ time}"` -> `UnknownToken(" time")`;
       `"{a{date}}"` -> `UnknownToken("a{date")`; `"a{date"` -> `"a{date"`;
       `"{date}}"` -> `"2026-03-07}"`.
    2. **Troca de caracteres.** No texto expandido, cada `/`, `\`, `:` ou caractere com
       `char::is_control()` vira `_`. (Isso acontece **antes** de aparar: `"\t"` -> `"_"`.)
    3. **Aparar.** Remova do início qualquer mistura de `.` e espaços
       (`trim_start_matches(|c: char| c == '.' || c.is_whitespace())`) e remova espaços do fim
       (`trim_end()`). Pontos no meio ou no fim ficam (`"fim."` -> `"fim."`).
    4. **Limite.** Mantenha só os primeiros `MAX_FILE_NAME_CHARS` caracteres
       (`chars().take(120)`) e aplique `trim_end()` de novo.
    5. Se o resultado for vazio, `Err(FileNameError::Empty)`; senão `Ok(resultado)`.

14. `file_name_with_extension` = `render_file_name(pattern, stamp)?` + `"."` +
    `format.extension()`. O limite de 120 vale só para o nome sem a extensão. Erros passam
    adiante sem mudança.

### Caminho único

15. Assinatura:

    ```rust
    pub fn unique_path(dir: &Path, file_name: &str, exists: impl Fn(&Path) -> bool) -> PathBuf;
    ```

    - Se `!exists(&dir.join(file_name))`, retorne `dir.join(file_name)`.
    - Senão, separe `file_name` no **último** `.` desde que ele não seja o primeiro caractere:
      `stem` = antes do ponto, `ext` = do ponto (inclusive) até o fim. Sem ponto, ou só com
      ponto inicial: `stem` = nome inteiro, `ext` = `""`.
    - Para `n` = 2, 3, 4…, candidato = `dir.join(format!("{stem} ({n}){ext}"))`; retorne o
      primeiro em que `exists` for `false` (o primeiro número livre, mesmo que números maiores
      já existam).
    - Exemplos: `shot.png` -> `shot (2).png` -> `shot (3).png`; `notes` -> `notes (2)`;
      `archive.tar.gz` -> `archive.tar (2).gz`; `.hidden` -> `.hidden (2)`.
    - Use `u32` para `n`; documente que `exists` precisa acabar devolvendo `false`.
    - Não acessa o disco: quem chama passa `|p| p.exists()`.

## Verificação

16. Antes de terminar, rode e obtenha saída zero em `cargo fmt --check`,
    `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings` e
    `cargo doc --workspace --no-deps` (ou `scripts/quality-gate.sh --task core`). Não altere
    `crates/lx-snippingtool/` nem os testes de aceite existentes; se algum teste antigo quebrar,
    pare e escale em vez de mudá-lo.
