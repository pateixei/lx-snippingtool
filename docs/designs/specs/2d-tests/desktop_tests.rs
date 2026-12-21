//! Módulo: `desktop_tests`
//! Objetivos: Testes de aceite da tarefa 2D.6: caminhos XDG do `.desktop` e do ícone, texto da
//! entrada (lançador `--home %f`, MIME só PNG/JPEG, ações e marcador de instalação), escape do
//! executável e instalação/remoção reversíveis que nunca sobrescrevem nem apagam arquivos alheios.
//! Principais itens: testes de `user_data_home`, `desktop_paths`, `desktop_exec_arg`,
//! `render_desktop_entry`, `is_installed_by_us`, `install_desktop_files` e
//! `uninstall_desktop_files`.
//! Última alteração: 2026-12-21

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use lx_snip_core::desktop::{
    desktop_exec_arg, desktop_paths, install_desktop_files, is_installed_by_us,
    render_desktop_entry, uninstall_desktop_files, user_data_home, DesktopError, APP_ID,
    DESKTOP_MIME_TYPES, INSTALL_MARKER,
};
use lx_snip_core::import::OPEN_FILE_EXTENSIONS;

/// Ícone falso usado nos testes.
const ICON: &[u8] = b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>";

/// Cria um diretório de dados temporário e vazio.
/// Input: `name` | Output: caminho do diretório.
fn data_home(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "lx-2d6-{name}-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Monta um leitor de ambiente falso.
/// Input: `pairs` | Output: função que devolve o valor do nome.
fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let map: HashMap<String, String> = pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    move |name: &str| map.get(name).cloned()
}

/// Pares chave/valor de um grupo do `.desktop`.
/// Input: `text` e `group` (ex.: `"[Desktop Entry]"`) | Output: mapa das chaves do grupo.
fn group(text: &str, group: &str) -> HashMap<String, String> {
    let mut inside = false;
    let mut map = HashMap::new();
    for line in text.lines() {
        if line.starts_with('[') {
            inside = line == group;
            continue;
        }
        if inside {
            if let Some((k, v)) = line.split_once('=') {
                map.insert(k.to_string(), v.to_string());
            }
        }
    }
    map
}

#[test]
fn constants() {
    assert_eq!(APP_ID, "io.github.lx_snippingtool.SnippingTool");
    assert_eq!(DESKTOP_MIME_TYPES, ["image/png", "image/jpeg"]);
    assert_eq!(INSTALL_MARKER, "X-LxSnippingTool-Installed=true");
    // Só o que "Abrir" aceita.
    assert_eq!(OPEN_FILE_EXTENSIONS, ["png", "jpg", "jpeg"]);
}

#[test]
fn data_home_follows_xdg() {
    assert_eq!(
        user_data_home(env(&[("XDG_DATA_HOME", "/x/data"), ("HOME", "/home/u")])),
        Some(PathBuf::from("/x/data"))
    );
    assert_eq!(
        user_data_home(env(&[("HOME", "/home/u")])),
        Some(PathBuf::from("/home/u/.local/share"))
    );
    // Relativo ou vazio é ignorado, como manda a especificação XDG.
    assert_eq!(
        user_data_home(env(&[("XDG_DATA_HOME", "rel"), ("HOME", "/home/u")])),
        Some(PathBuf::from("/home/u/.local/share"))
    );
    assert_eq!(
        user_data_home(env(&[("XDG_DATA_HOME", ""), ("HOME", "/home/u")])),
        Some(PathBuf::from("/home/u/.local/share"))
    );
    assert_eq!(user_data_home(env(&[])), None);
    assert_eq!(user_data_home(env(&[("HOME", "relative")])), None);
}

#[test]
fn paths_inside_data_home() {
    let paths = desktop_paths(Path::new("/d"));
    assert_eq!(
        paths.desktop_file,
        PathBuf::from("/d/applications/io.github.lx_snippingtool.SnippingTool.desktop")
    );
    assert_eq!(
        paths.icon_file,
        PathBuf::from("/d/icons/hicolor/scalable/apps/io.github.lx_snippingtool.SnippingTool.svg")
    );
}

#[test]
fn exec_argument_quoting() {
    assert_eq!(
        desktop_exec_arg(Path::new("/home/u/.local/bin/lx-snippingtool")).unwrap(),
        "/home/u/.local/bin/lx-snippingtool"
    );
    assert_eq!(
        desktop_exec_arg(Path::new("/opt/My Apps/lx-snippingtool")).unwrap(),
        "\"/opt/My Apps/lx-snippingtool\""
    );
    for bad in [
        "", "/a\"b", "/a`b", "/a$b", "/a\\b", "/a%b", "/a'b", "/a\nb", "/a\tb",
    ] {
        assert!(
            matches!(
                desktop_exec_arg(Path::new(bad)),
                Err(DesktopError::UnsupportedExePath(_))
            ),
            "{bad:?}"
        );
    }
}

#[test]
fn rendered_entry() {
    let text = render_desktop_entry("/bin/lx", true);
    assert!(text.starts_with("[Desktop Entry]\n"));
    assert!(text.ends_with('\n'));
    let main = group(&text, "[Desktop Entry]");
    assert_eq!(main["Type"], "Application");
    assert_eq!(main["Name"], "Snipping Tool");
    assert_eq!(main["Name[pt_BR]"], "Ferramenta de Captura");
    assert_eq!(main["Exec"], "/bin/lx --home %f");
    assert_eq!(main["Icon"], APP_ID);
    assert_eq!(main["Terminal"], "false");
    assert_eq!(main["MimeType"], "image/png;image/jpeg;");
    assert_eq!(main["Actions"], "NewSnip;History;Settings;");
    assert_eq!(main["StartupWMClass"], "lx-snippingtool");
    assert_eq!(main["X-LxSnippingTool-Installed"], "true");
    let new = group(&text, "[Desktop Action NewSnip]");
    assert_eq!(new["Exec"], "/bin/lx --mode rect");
    assert_eq!(new["Name[pt_BR]"], "Nova captura");
    let history = group(&text, "[Desktop Action History]");
    assert_eq!(history["Exec"], "/bin/lx --history");
    let settings = group(&text, "[Desktop Action Settings]");
    assert_eq!(settings["Exec"], "/bin/lx --settings");
    assert_eq!(settings["Name[pt_BR]"], "Ajustes");
    assert!(is_installed_by_us(&text));

    let package = render_desktop_entry("lx-snippingtool", false);
    assert!(!package.contains(INSTALL_MARKER));
    assert!(!is_installed_by_us(&package));
    assert_eq!(
        group(&package, "[Desktop Entry]")["Exec"],
        "lx-snippingtool --home %f"
    );
}

#[test]
fn install_then_uninstall_restores_the_previous_state() {
    let home = data_home("roundtrip");
    let exe = Path::new("/home/u/.local/bin/lx-snippingtool");
    let report = install_desktop_files(&home, exe, ICON).unwrap();
    assert!(report.icon_written);
    assert_eq!(report.paths, desktop_paths(&home));
    let text = std::fs::read_to_string(&report.paths.desktop_file).unwrap();
    assert_eq!(text, render_desktop_entry(exe.to_str().unwrap(), true));
    assert_eq!(std::fs::read(&report.paths.icon_file).unwrap(), ICON);

    // Reinstalar atualiza sem erro (o arquivo é nosso).
    let other = Path::new("/opt/lx/lx-snippingtool");
    install_desktop_files(&home, other, ICON).unwrap();
    let text = std::fs::read_to_string(&report.paths.desktop_file).unwrap();
    assert!(text.contains("Exec=/opt/lx/lx-snippingtool --home %f"));

    let removed = uninstall_desktop_files(&home, ICON).unwrap();
    assert_eq!(
        removed.removed,
        vec![
            report.paths.desktop_file.clone(),
            report.paths.icon_file.clone()
        ]
    );
    assert!(removed.kept.is_empty());
    assert!(!report.paths.desktop_file.exists());
    assert!(!report.paths.icon_file.exists());
    // Os diretórios ficam.
    assert!(home.join("applications").is_dir());

    // Remover de novo não faz nada.
    let again = uninstall_desktop_files(&home, ICON).unwrap();
    assert!(again.removed.is_empty() && again.kept.is_empty());
}

#[test]
fn foreign_desktop_file_is_never_touched() {
    let home = data_home("foreign");
    let paths = desktop_paths(&home);
    std::fs::create_dir_all(paths.desktop_file.parent().unwrap()).unwrap();
    std::fs::write(&paths.desktop_file, "[Desktop Entry]\nName=Mine\n").unwrap();

    let err = install_desktop_files(&home, Path::new("/bin/lx"), ICON).unwrap_err();
    assert_eq!(err, DesktopError::NotOurs(paths.desktop_file.clone()));
    assert_eq!(
        std::fs::read_to_string(&paths.desktop_file).unwrap(),
        "[Desktop Entry]\nName=Mine\n"
    );
    assert!(!paths.icon_file.exists(), "nada pode ser gravado");

    let report = uninstall_desktop_files(&home, ICON).unwrap();
    assert!(report.removed.is_empty());
    assert_eq!(report.kept, vec![paths.desktop_file.clone()]);
    assert!(paths.desktop_file.exists());
}

#[test]
fn foreign_icon_is_kept() {
    let home = data_home("icon");
    let paths = desktop_paths(&home);
    std::fs::create_dir_all(paths.icon_file.parent().unwrap()).unwrap();
    std::fs::write(&paths.icon_file, b"<svg>user</svg>").unwrap();

    let report = install_desktop_files(&home, Path::new("/bin/lx"), ICON).unwrap();
    assert!(!report.icon_written);
    assert_eq!(std::fs::read(&paths.icon_file).unwrap(), b"<svg>user</svg>");
    assert!(paths.desktop_file.exists());

    let removed = uninstall_desktop_files(&home, ICON).unwrap();
    assert_eq!(removed.removed, vec![paths.desktop_file.clone()]);
    assert_eq!(removed.kept, vec![paths.icon_file.clone()]);
    assert!(paths.icon_file.exists());
}

#[test]
fn bad_exe_path_writes_nothing() {
    let home = data_home("badexe");
    let err = install_desktop_files(&home, Path::new("/a$b/lx"), ICON).unwrap_err();
    assert!(matches!(err, DesktopError::UnsupportedExePath(_)));
    assert!(!desktop_paths(&home).desktop_file.exists());
    assert!(!desktop_paths(&home).icon_file.exists());
}

#[test]
fn marker_detection() {
    assert!(is_installed_by_us("a=b\nX-LxSnippingTool-Installed=true\n"));
    assert!(is_installed_by_us("  X-LxSnippingTool-Installed=true  "));
    assert!(!is_installed_by_us("X-LxSnippingTool-Installed=false\n"));
    assert!(!is_installed_by_us(""));
}
