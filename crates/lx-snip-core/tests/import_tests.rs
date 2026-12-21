//! Módulo: `import_tests`
//! Objetivos: Testes de aceite da tarefa 2B.4: decodificação limitada de imagens abertas de arquivo
//! ou coladas da área de transferência (PNG e JPEG), rejeição de dados vazios, corrompidos, de
//! formato não anunciado ou grandes demais, e filtro de extensões do diálogo "Abrir".
//! Principais itens: testes de `decode_image`, `ImportedImage`, `ImportError`,
//! `MAX_IMPORT_DIMENSION`, `MAX_IMPORT_BYTES`, `OPEN_FILE_EXTENSIONS` e `has_supported_extension`.
//! Última alteração: 2026-12-21

use std::io::Cursor;
use std::path::Path;

use lx_snip_core::export::{encode_rgba, ExportFormat};
use lx_snip_core::import::{
    decode_image, has_supported_extension, ImportError, ImportedImage, MAX_IMPORT_BYTES,
    MAX_IMPORT_DIMENSION, OPEN_FILE_EXTENSIONS,
};

/// Codifica uma imagem RGBA sólida no formato pedido pelo crate `image`.
/// Input: largura, altura e formato | Output: bytes codificados.
fn encode_with_image(width: u32, height: u32, format: image::ImageFormat) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(width, height, image::Rgba([10, 20, 30, 255]));
    let mut out = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut out, format)
        .unwrap();
    out.into_inner()
}

#[test]
fn limits_have_the_agreed_values() {
    assert_eq!(MAX_IMPORT_DIMENSION, 16_384);
    assert_eq!(MAX_IMPORT_BYTES, 256 * 1024 * 1024);
    assert_eq!(OPEN_FILE_EXTENSIONS, ["png", "jpg", "jpeg"]);
}

#[test]
fn png_round_trips_to_straight_rgba() {
    let rgba: Vec<u8> = vec![
        255, 0, 0, 255, 0, 255, 0, 128, //
        0, 0, 255, 0, 9, 8, 7, 6,
    ];
    let png = encode_rgba(&rgba, 2, 2, ExportFormat::Png).unwrap();
    assert_eq!(
        decode_image(&png).unwrap(),
        ImportedImage {
            rgba,
            width: 2,
            height: 2,
        }
    );
}

#[test]
fn jpeg_is_decoded_to_opaque_rgba() {
    let jpeg = encode_rgba(
        &[200u8; 4 * 8 * 4],
        8,
        4,
        ExportFormat::Jpeg { quality: 90 },
    )
    .unwrap();
    let decoded = decode_image(&jpeg).unwrap();
    assert_eq!((decoded.width, decoded.height), (8, 4));
    assert_eq!(decoded.rgba.len(), 8 * 4 * 4);
    assert!(decoded.rgba.chunks(4).all(|px| px[3] == 255));
}

#[test]
fn empty_input_is_reported_as_empty() {
    assert_eq!(decode_image(&[]), Err(ImportError::Empty));
}

#[test]
fn garbage_is_a_decode_error() {
    assert!(matches!(
        decode_image(b"definitely not an image"),
        Err(ImportError::Decode(_))
    ));
}

#[test]
fn truncated_png_is_a_decode_error() {
    let png = encode_rgba(&[1u8; 4 * 16 * 16], 16, 16, ExportFormat::Png).unwrap();
    let cut = &png[..png.len() / 2];
    assert!(matches!(decode_image(cut), Err(ImportError::Decode(_))));
}

#[test]
fn formats_other_than_png_and_jpeg_are_refused() {
    let bmp = encode_with_image(2, 2, image::ImageFormat::Bmp);
    assert!(matches!(decode_image(&bmp), Err(ImportError::Decode(_))));
    let gif = encode_with_image(2, 2, image::ImageFormat::Gif);
    assert!(matches!(decode_image(&gif), Err(ImportError::Decode(_))));
}

#[test]
fn dimensions_above_the_limit_are_refused_before_decoding() {
    let wide = encode_with_image(MAX_IMPORT_DIMENSION + 1, 1, image::ImageFormat::Png);
    assert_eq!(
        decode_image(&wide),
        Err(ImportError::TooLarge {
            width: MAX_IMPORT_DIMENSION + 1,
            height: 1,
        })
    );
    let tall = encode_with_image(1, MAX_IMPORT_DIMENSION + 1, image::ImageFormat::Png);
    assert_eq!(
        decode_image(&tall),
        Err(ImportError::TooLarge {
            width: 1,
            height: MAX_IMPORT_DIMENSION + 1,
        })
    );
}

#[test]
fn dimensions_at_the_limit_are_accepted() {
    let edge = encode_with_image(MAX_IMPORT_DIMENSION, 1, image::ImageFormat::Png);
    let decoded = decode_image(&edge).unwrap();
    assert_eq!((decoded.width, decoded.height), (MAX_IMPORT_DIMENSION, 1));
}

#[test]
fn error_messages_are_stable() {
    assert_eq!(ImportError::Empty.to_string(), "no image data");
    assert_eq!(
        ImportError::TooManyBytes(5).to_string(),
        "image data is larger than the limit (5 bytes)"
    );
    assert_eq!(
        ImportError::TooLarge {
            width: 20000,
            height: 1
        }
        .to_string(),
        "image is too large: 20000x1"
    );
    assert_eq!(
        ImportError::Decode("x".to_string()).to_string(),
        "unsupported or corrupt image: x"
    );
}

#[test]
fn open_dialog_extension_filter() {
    assert!(has_supported_extension(Path::new("/a/b.png")));
    assert!(has_supported_extension(Path::new("/a/b.PNG")));
    assert!(has_supported_extension(Path::new("b.jpg")));
    assert!(has_supported_extension(Path::new("b.JpEg")));
    assert!(!has_supported_extension(Path::new("b.gif")));
    assert!(!has_supported_extension(Path::new("b")));
    assert!(!has_supported_extension(Path::new(".png")));
    assert!(!has_supported_extension(Path::new("b.png.txt")));
}
