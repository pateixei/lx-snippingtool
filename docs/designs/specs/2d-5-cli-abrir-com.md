# Tarefa 2D.5 — Argumento `FILE`, editor só com PNG/JPEG e `.desktop` com "Abrir com"

Pré-requisitos: 2D.4 concluída.
Tipo de tarefa: **`app`**.

Teste de aceite (o agente principal copia e commita antes):
`docs/designs/specs/2d-tests/open_with_acceptance.rs` →
`crates/lx-snippingtool/src/tests/open_with_acceptance.rs`. **Você** acrescenta no fim de
`main.rs`, depois dos outros blocos `#[cfg(test)] #[path = ...]`:

```rust
#[cfg(test)]
#[path = "tests/open_with_acceptance.rs"]
mod open_with_acceptance;
```

Arquivos que você pode alterar:
- `crates/lx-snippingtool/src/cli.rs`;
- `crates/lx-snippingtool/src/main.rs`;
- `packaging/io.github.lx_snippingtool.SnippingTool.desktop`.

Não toque em testes existentes, em `editor.rs` (o `EditorState::from_png_file` do histórico fica
como está), no núcleo nem em `Cargo.toml`.

Siga o `AGENTS.md`. Proibido em linhas novas: `.unwrap()`/`.expect()` fora de testes, `unsafe`,
`#[allow(...)]`, `todo!`, `dbg!`.

## Parte A — `cli.rs`

1. Campo novo em `Cli`, **por último**:

   ```rust
   /// PNG or JPEG file to open in the editor (used by "Open With" through `%f`).
   #[arg(value_name = "FILE")]
   pub file: Option<PathBuf>,
   ```

   Sem `conflicts_with`: os conflitos são do núcleo (`LaunchError::OpenConflict`). Só um arquivo
   é aceito (dois posicionais = erro do `clap`, automático).
2. Em `launch_args`, troque `open_file: None,` por `open_file: self.file.clone(),`.
3. Atualize `Armazena:` de `Cli` (acrescente `file`) e o `//!`.

## Parte B — `main.rs`: abrir só o que é anunciado

1. Imports: `use lx_snip_core::import::{decode_image, ImportError, MAX_IMPORT_BYTES};`.
2. Função nova, logo depois de `editor_from_reader`:

   ```rust
   /// Abre o editor a partir de um arquivo PNG ou JPEG, com os limites de `import::decode_image`.
   /// Input: `path` do arquivo | Output: `EditorState` ou a mensagem de erro com o caminho; outros
   /// formatos (GIF, BMP, WebP etc.) são recusados mesmo quando a crate `image` os decodificaria.
   fn editor_from_file(path: &std::path::Path) -> Result<EditorState, String> {
       let fail = |reason: String| format!("failed to open {}: {reason}", path.display());
       let meta = std::fs::metadata(path).map_err(|e| fail(e.to_string()))?;
       if meta.len() > MAX_IMPORT_BYTES as u64 {
           return Err(fail(ImportError::TooManyBytes(MAX_IMPORT_BYTES).to_string()));
       }
       let bytes = std::fs::read(path).map_err(|e| fail(e.to_string()))?;
       let image = decode_image(&bytes).map_err(|e| fail(e.to_string()))?;
       Ok(EditorState::new(image.rgba, image.width, image.height))
   }
   ```

3. Em `main()`, no braço `LaunchIntent::Editor(path)` de `initial_phase`, troque
   `EditorState::from_png_file(path)` por `editor_from_file(path)`. O caso `"-"` (entrada padrão)
   continua em `editor_from_reader`.
4. Atualize o `//!` de `main.rs` (cite `editor_from_file`).

## Parte C — `.desktop`

No grupo `[Desktop Entry]` de `packaging/io.github.lx_snippingtool.SnippingTool.desktop`:
- `Exec=lx-snippingtool --home` vira `Exec=lx-snippingtool --home %f`;
- acrescente, logo depois do `Exec`, a linha `MimeType=image/png;image/jpeg;`.

Nada mais muda no arquivo (as ações `NewSnip`, `History` e `Settings` ficam iguais). O ícone e os
nomes em pt-BR entram na 2D.7.

## Bordas que o teste cobre

- `lx-snippingtool /img/a.png` → `open_file` presente; sem argumento → `None`.
- `--home "/img/a b.jpg"` → `LaunchIntent::Editor`.
- Dois arquivos → erro do `clap`; `--mode rect a.png` → erro do plano.
- `.desktop`: `Exec` com `%f`, `MimeType` exato, ações iguais.
- `editor_from_file`: PNG e JPEG abrem (dimensões certas); GIF, BMP e arquivo ausente falham, e a
  mensagem cita o caminho.

## Verificação

1. `scripts/quality-gate.sh --task app`.
2. `desktop-file-validate packaging/io.github.lx_snippingtool.SnippingTool.desktop` (só o aviso
   antigo sobre duas categorias principais é aceitável).
