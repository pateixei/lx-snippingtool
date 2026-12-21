//! Módulo: `desktop_install_acceptance`
//! Objetivos: Testes de aceite da tarefa 2D.7, compilados como submódulo de `main`
//! (`#[cfg(test)] #[path = "tests/desktop_install_acceptance.rs"] mod
//! desktop_install_acceptance;`): flags `--install-desktop`/`--uninstall-desktop`, `.desktop` do
//! pacote idêntico ao gerado pelo núcleo (com o ícone próprio), ícone embutido igual ao do
//! repositório e pacotes DEB/RPM instalando o ícone.
//! Principais itens: testes de `Cli`, de `ICON_SVG` e dos textos de `packaging/` e `Cargo.toml`.
//! Última alteração: 2026-12-21

use clap::Parser;
use lx_snip_core::desktop::{render_desktop_entry, APP_ID};

use crate::cli::Cli;

/// `.desktop` do pacote.
const DESKTOP: &str =
    include_str!("../../../../packaging/io.github.lx_snippingtool.SnippingTool.desktop");
/// Ícone do repositório.
const SVG: &[u8] =
    include_bytes!("../../../../packaging/io.github.lx_snippingtool.SnippingTool.svg");
/// Manifesto do binário (metadados DEB/RPM).
const MANIFEST: &str = include_str!("../../Cargo.toml");

/// Faz o parsing de `args` precedidos do nome do executável.
/// Input: argumentos sem o nome do programa | Output: `Cli` ou o erro do `clap`.
fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
    Cli::try_parse_from(std::iter::once("lx-snippingtool").chain(args.iter().copied()))
}

#[test]
fn flags_parse_and_conflict() {
    let cli = parse(&["--install-desktop"]).unwrap();
    assert!(cli.install_desktop && !cli.uninstall_desktop);
    let cli = parse(&["--uninstall-desktop"]).unwrap();
    assert!(cli.uninstall_desktop && !cli.install_desktop);
    assert!(parse(&["--install-desktop", "--uninstall-desktop"]).is_err());
    let cli = parse(&[]).unwrap();
    assert!(!cli.install_desktop && !cli.uninstall_desktop);
}

#[test]
fn packaged_desktop_file_matches_the_core_template() {
    assert_eq!(DESKTOP, render_desktop_entry("lx-snippingtool", false));
    assert!(DESKTOP.contains(&format!("Icon={APP_ID}\n")));
}

#[test]
fn repository_icon_is_an_svg() {
    assert!(String::from_utf8_lossy(SVG).contains("<svg"));
}

#[cfg(target_os = "linux")]
#[test]
fn embedded_icon_is_the_repository_icon() {
    assert_eq!(super::ICON_SVG, SVG);
}

#[test]
fn packages_install_the_icon() {
    let dest = "usr/share/icons/hicolor/scalable/apps/io.github.lx_snippingtool.SnippingTool.svg";
    assert_eq!(MANIFEST.matches(dest).count(), 2, "DEB e RPM");
    assert_eq!(
        MANIFEST
            .matches("../../packaging/io.github.lx_snippingtool.SnippingTool.svg")
            .count(),
        2
    );
}
