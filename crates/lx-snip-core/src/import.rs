//! Módulo: `import`
//! Objetivos: Decodificar bytes de imagens importadas (arquivo lido ou área de transferência) em RGBA8,
//! aplicando limites de tamanho e de bytes e aceitando apenas os formatos anunciados no diálogo "Abrir".
//! Principais itens: `ImportedImage`, `ImportError`, `decode_image`, `has_supported_extension`,
//! `MAX_IMPORT_DIMENSION`, `MAX_IMPORT_BYTES` e `OPEN_FILE_EXTENSIONS`.
//! Última alteração: 2026-12-21

use std::io::Cursor;
use std::path::Path;

use image::ImageReader;
use thiserror::Error;

/// Maior largura ou altura aceita, em pixels.
pub const MAX_IMPORT_DIMENSION: u32 = 16_384;
/// Maior quantidade de bytes codificados aceita.
pub const MAX_IMPORT_BYTES: usize = 256 * 1024 * 1024;
/// Extensões oferecidas no diálogo "Abrir" (minúsculas, sem ponto).
pub const OPEN_FILE_EXTENSIONS: [&str; 3] = ["png", "jpg", "jpeg"];

/// Imagem importada já convertida para RGBA8 reto, pronta para desenho na cena.
/// Armazena: `rgba` (bytes RGBA8 linha a linha, sem padding), `width` e `height` | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedImage {
    /// Bytes RGBA8 reto, linha a linha, sem padding entre linhas.
    pub rgba: Vec<u8>,
    /// Largura da imagem em pixels.
    pub width: u32,
    /// Altura da imagem em pixels.
    pub height: u32,
}

/// Enumera erros possíveis ao decodificar bytes de uma imagem importada.
/// Armazena: variantes `Empty`, `TooManyBytes`, `TooLarge` e `Decode` | Principais métodos: `Display`, `Error`.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ImportError {
    /// Os bytes recebidos estavam vazios.
    #[error("no image data")]
    Empty,
    /// Os bytes recebidos excedem `MAX_IMPORT_BYTES`.
    #[error("image data is larger than the limit ({0} bytes)")]
    TooManyBytes(usize),
    /// Alguma dimensão informada excede `MAX_IMPORT_DIMENSION`.
    #[error("image is too large: {width}x{height}")]
    TooLarge {
        /// Largura declarada em pixels.
        width: u32,
        /// Altura declarada em pixels.
        height: u32,
    },
    /// Formato não anunciado ou dados corrompidos/truncados.
    #[error("unsupported or corrupt image: {0}")]
    Decode(String),
}

/// Constrói o leitor de imagem a partir dos bytes, tentando adivinhar o formato.
/// Input: `bytes` com a imagem codificada | Output: leitor com o formato detectado, ou `Err` de E/S.
fn make_reader(bytes: &[u8]) -> Result<ImageReader<Cursor<&[u8]>>, std::io::Error> {
    ImageReader::new(Cursor::new(bytes)).with_guessed_format()
}

/// Recusa qualquer formato além de PNG e JPEG, os únicos anunciados na interface.
/// Input: leitor com formato já tentado na detecção | Output: `Ok(())` para PNG/JPEG, `Err(Decode)` caso contrário.
fn ensure_announced_format(reader: &ImageReader<Cursor<&[u8]>>) -> Result<(), ImportError> {
    match reader.format() {
        Some(image::ImageFormat::Png) | Some(image::ImageFormat::Jpeg) => Ok(()),
        _ => Err(ImportError::Decode("unsupported format".to_string())),
    }
}

/// Decodifica bytes de PNG ou JPEG em RGBA8 reto, com limites de dimensão e de memória.
/// A orientação EXIF não é aplicada nesta etapa: a imagem sai na orientação dos pixels codificados.
/// Input: `bytes` com a imagem codificada | Output: `ImportedImage` ou `ImportError`.
pub fn decode_image(bytes: &[u8]) -> Result<ImportedImage, ImportError> {
    if bytes.is_empty() {
        return Err(ImportError::Empty);
    }
    if bytes.len() > MAX_IMPORT_BYTES {
        return Err(ImportError::TooManyBytes(bytes.len()));
    }

    let reader = make_reader(bytes).map_err(|e| ImportError::Decode(e.to_string()))?;
    ensure_announced_format(&reader)?;
    let (width, height) = reader
        .into_dimensions()
        .map_err(|e| ImportError::Decode(e.to_string()))?;
    if width > MAX_IMPORT_DIMENSION || height > MAX_IMPORT_DIMENSION {
        return Err(ImportError::TooLarge { width, height });
    }

    let mut reader = make_reader(bytes).map_err(|e| ImportError::Decode(e.to_string()))?;
    ensure_announced_format(&reader)?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_IMPORT_DIMENSION);
    limits.max_image_height = Some(MAX_IMPORT_DIMENSION);
    limits.max_alloc = Some(1 << 30);
    reader.limits(limits);

    let img = reader
        .decode()
        .map_err(|e| ImportError::Decode(e.to_string()))?
        .to_rgba8();
    let (width, height) = img.dimensions();
    Ok(ImportedImage {
        rgba: img.into_raw(),
        width,
        height,
    })
}

/// Diz se a extensão do caminho está entre as extensões anunciadas no diálogo "Abrir".
/// Input: `path` qualquer | Output: `true` para extensão PNG/JPEG em minúsculas, `false` caso contrário.
pub fn has_supported_extension(path: &Path) -> bool {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some(ext) => OPEN_FILE_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()),
        None => false,
    }
}
