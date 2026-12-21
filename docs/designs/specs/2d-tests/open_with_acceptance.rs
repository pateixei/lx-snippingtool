//! Módulo: `open_with_acceptance`
//! Objetivos: Testes de aceite da tarefa 2D.5, compilados como submódulo de `main`
//! (`#[cfg(test)] #[path = "tests/open_with_acceptance.rs"] mod open_with_acceptance;`): o
//! argumento posicional `FILE` chega a `LaunchArgs::open_file` (inclusive com `--home`, como no
//! `Exec=... --home %f` do `.desktop`), o `.desktop` principal anuncia só PNG e JPEG, e
//! `editor_from_file` abre PNG e JPEG e recusa os demais formatos.
//! Principais itens: testes de `Cli`, `Cli::launch_args`, `plan_launch`, `editor_from_file` e do
//! texto de `packaging/io.github.lx_snippingtool.SnippingTool.desktop`.
//! Última alteração: 2026-12-21

use std::io::Cursor;
use std::path::{Path, PathBuf};

use clap::Parser;
use lx_snip_core::launch::{plan_launch, LaunchIntent};

use crate::cli::Cli;

/// Conteúdo do `.desktop` principal do repositório.
const DESKTOP: &str =
    include_str!("../../../../packaging/io.github.lx_snippingtool.SnippingTool.desktop");

/// Faz o parsing de `args` precedidos do nome do executável.
/// Input: argumentos sem o nome do programa | Output: `Cli` ou o erro do `clap`.
fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
    Cli::try_parse_from(std::iter::once("lx-snippingtool").chain(args.iter().copied()))
}

/// Linhas `chave=valor` do grupo `[Desktop Entry]` (antes do primeiro `[Desktop Action`).
/// Input: nenhum | Output: vetor de pares (chave, valor).
fn main_entry() -> Vec<(String, String)> {
    let head = match DESKTOP.find("[Desktop Action") {
        Some(index) => &DESKTOP[..index],
        None => DESKTOP,
    };
    head.lines()
        .filter_map(|line| line.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect()
}

/// Valor de uma chave do grupo principal do `.desktop`.
/// Input: `key` | Output: o valor ou `None`.
fn entry_value(key: &str) -> Option<String> {
    main_entry()
        .into_iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v)
}

/// Grava uma imagem 3x2 no formato pedido em um arquivo temporário.
/// Input: `format` e `ext` | Output: caminho do arquivo gravado.
fn temp_image(format: image::ImageFormat, ext: &str) -> PathBuf {
    let img = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        3,
        2,
        image::Rgb([10, 200, 30]),
    ));
    let mut bytes = Cursor::new(Vec::new());
    img.write_to(&mut bytes, format).unwrap();
    let path = std::env::temp_dir().join(format!(
        "lx-2d5-{}-{}.{ext}",
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    std::fs::write(&path, bytes.into_inner()).unwrap();
    path
}

#[test]
fn positional_file_reaches_launch_args() {
    let cli = parse(&["/img/a.png"]).unwrap();
    assert_eq!(
        cli.launch_args().open_file,
        Some(PathBuf::from("/img/a.png"))
    );
    let cli = parse(&[]).unwrap();
    assert_eq!(cli.launch_args().open_file, None);
}

#[test]
fn home_with_file_opens_the_editor() {
    let cli = parse(&["--home", "/img/a b.jpg"]).unwrap();
    let args = cli.launch_args();
    assert!(args.home);
    assert_eq!(
        plan_launch(&args).unwrap().intent,
        LaunchIntent::Editor(PathBuf::from("/img/a b.jpg"))
    );
}

#[test]
fn only_one_file_is_accepted() {
    assert!(parse(&["a.png", "b.png"]).is_err());
}

#[test]
fn file_with_capture_flags_is_refused_by_the_plan() {
    let cli = parse(&["--mode", "rect", "a.png"]).unwrap();
    assert!(plan_launch(&cli.launch_args()).is_err());
}

#[test]
fn desktop_entry_announces_open_with() {
    assert_eq!(
        entry_value("Exec").as_deref(),
        Some("lx-snippingtool --home %f")
    );
    assert_eq!(
        entry_value("MimeType").as_deref(),
        Some("image/png;image/jpeg;")
    );
    // As ações continuam iguais.
    assert!(DESKTOP.contains("Exec=lx-snippingtool --mode rect\n"));
    assert!(DESKTOP.contains("Exec=lx-snippingtool --history\n"));
    assert!(DESKTOP.contains("Exec=lx-snippingtool --settings"));
}

#[test]
fn editor_opens_png_and_jpeg() {
    for (format, ext) in [
        (image::ImageFormat::Png, "png"),
        (image::ImageFormat::Jpeg, "jpg"),
    ] {
        let path = temp_image(format, ext);
        let editor = match super::editor_from_file(&path) {
            Ok(editor) => editor,
            Err(err) => panic!("{ext}: {err}"),
        };
        let _ = std::fs::remove_file(&path);
        assert_eq!((editor.width, editor.height), (3, 2));
    }
}

#[test]
fn editor_refuses_other_formats_and_missing_files() {
    for (format, ext) in [
        (image::ImageFormat::Gif, "gif"),
        (image::ImageFormat::Bmp, "bmp"),
    ] {
        let path = temp_image(format, ext);
        let result = super::editor_from_file(&path);
        let _ = std::fs::remove_file(&path);
        match result {
            Ok(_) => panic!("{ext} deveria ser recusado"),
            Err(err) => assert!(err.contains(&path.display().to_string()), "{err}"),
        }
    }
    assert!(super::editor_from_file(Path::new("/nonexistent/lx-2d5.png")).is_err());
}
