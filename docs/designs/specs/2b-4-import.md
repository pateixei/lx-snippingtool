# Tarefa 2B.4 — decodificação limitada de imagens importadas (`lx-snip-core::import`)

Crie `crates/lx-snip-core/src/import.rs` e, em `crates/lx-snip-core/src/lib.rs`, adicione
`pub mod import;` em ordem alfabética, depois de `geometry` e antes de `launch`, se existir, ou de
`platform`. Atualize o `//!` de `lib.rs` (`Última alteração: 2026-12-21`).
Não mude `Cargo.toml`: o crate `image` 0.25 já é dependência, com os formatos padrão.
Testes de aceite: `crates/lx-snip-core/tests/import_tests.rs` (não altere).
Siga o `AGENTS.md`:
- `//!` na linha 1;
- `///` com `Input:`/`Output:` em toda função, inclusive privadas;
- `///` com `Armazena:` em todo tipo;
- doc em todo item público.

Proibido: `.unwrap()`/`.expect()` fora de testes, `unsafe`, `#[allow(...)]`. Sem acesso a disco:
quem chama lê o arquivo ou a área de transferência e passa os bytes.

## API (exata)

```rust
use std::io::Cursor;
use std::path::Path;

use thiserror::Error;

/// Maior largura ou altura aceita, em pixels.
pub const MAX_IMPORT_DIMENSION: u32 = 16_384;
/// Maior quantidade de bytes codificados aceita.
pub const MAX_IMPORT_BYTES: usize = 256 * 1024 * 1024;
/// Extensões oferecidas no diálogo "Abrir" (minúsculas, sem ponto).
pub const OPEN_FILE_EXTENSIONS: [&str; 3] = ["png", "jpg", "jpeg"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedImage {
    pub rgba: Vec<u8>,   // RGBA8 reto, linha a linha, sem padding
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ImportError {
    #[error("no image data")]
    Empty,
    #[error("image data is larger than the limit ({0} bytes)")]
    TooManyBytes(usize),
    #[error("image is too large: {width}x{height}")]
    TooLarge { width: u32, height: u32 },
    #[error("unsupported or corrupt image: {0}")]
    Decode(String),
}

pub fn decode_image(bytes: &[u8]) -> Result<ImportedImage, ImportError>;
pub fn has_supported_extension(path: &Path) -> bool;
```

## Regras de `decode_image`, em ordem

1. `bytes.is_empty()` → `Err(Empty)`.
2. `bytes.len() > MAX_IMPORT_BYTES` → `Err(TooManyBytes(bytes.len()))`.
3. Crie o leitor com `image::ImageReader::new(Cursor::new(bytes)).with_guessed_format()`. Um erro
   de E/S vira `Decode(e.to_string())`.
   - Se `reader.format()` não for `Some(image::ImageFormat::Png)` nem
     `Some(image::ImageFormat::Jpeg)`, devolva `Err(Decode("unsupported format".to_string()))`.
     BMP, GIF e outros são recusados mesmo que o `image` saiba lê-los, porque só PNG e JPEG são
     anunciados.
   - Para não repetir esse trecho, faça uma função privada que monta o leitor.
4. Leia as dimensões **antes de decodificar**: `into_dimensions()` num leitor, que é consumido;
   erro → `Decode`. Se `width > MAX_IMPORT_DIMENSION` ou `height > MAX_IMPORT_DIMENSION`, devolva
   `Err(TooLarge { width, height })`. Exatamente `16_384` é aceito.
5. Crie um segundo leitor (passo 3) e aplique limites com
   `let mut limits = image::Limits::default();`:
   - `limits.max_image_width = Some(MAX_IMPORT_DIMENSION)`;
   - `limits.max_image_height = Some(MAX_IMPORT_DIMENSION)`;
   - `limits.max_alloc = Some(1 << 30)`;
   - `reader.limits(limits)`.
6. `reader.decode()`, com erro → `Decode(e.to_string())`. Depois `.to_rgba8()` e devolva
   `ImportedImage { rgba: img.into_raw(), width, height }`.
   - O PNG preserva RGBA reto, inclusive pixels com alfa 0: os testes comparam os bytes exatos.
   - O JPEG sai opaco.

A orientação EXIF não é aplicada nesta etapa; registre isso no `///`.

## `has_supported_extension`

`path.extension()` em UTF-8 e em minúsculas, contido em `OPEN_FILE_EXTENSIONS`.
- `"b.JpEg"` → `true`;
- `".png"` (sem extensão para o `Path`), `"b"`, `"b.gif"`, `"b.png.txt"` → `false`.

## Verificação

Rode `scripts/quality-gate.sh --task core` ou, com saída zero:
- `cargo fmt --check`
- `cargo test --workspace`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo doc --workspace --no-deps`
