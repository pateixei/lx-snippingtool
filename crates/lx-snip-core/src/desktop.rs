//! Módulo: `desktop`
//! Objetivos: Gerar a entrada `.desktop` (lançador, "Abrir com" para PNG/JPEG e ações) e instalá-la
//! ou removê-la com o ícone no diretório de dados do usuário, de forma reversível, sem tocar em
//! arquivos que o app não criou.
//! Principais itens: `APP_ID`, `DESKTOP_MIME_TYPES`, `INSTALL_MARKER`, `DesktopPaths`, `DesktopError`,
//! `InstallReport`, `UninstallReport`, `user_data_home`, `desktop_paths`, `desktop_exec_arg`,
//! `render_desktop_entry`, `is_installed_by_us`, `install_desktop_files` e `uninstall_desktop_files`.
//! Última alteração: 2026-12-21

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Identificador da aplicação usado nos nomes dos arquivos e no `StartupWMClass`.
pub const APP_ID: &str = "io.github.lx_snippingtool.SnippingTool";

/// Só os tipos MIME que `import::decode_image` decodifica.
pub const DESKTOP_MIME_TYPES: [&str; 2] = ["image/png", "image/jpeg"];

/// Marcador que identifica uma entrada `.desktop` criada pela instalação do app.
pub const INSTALL_MARKER: &str = "X-LxSnippingTool-Installed=true";

/// Caminhos dos arquivos de instalação no diretório de dados do usuário.
/// Armazena: `desktop_file` e `icon_file` | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopPaths {
    /// Caminho da entrada `.desktop` da aplicação.
    pub desktop_file: PathBuf,
    /// Caminho do ícone SVG da aplicação.
    pub icon_file: PathBuf,
}

/// Erros de validação, leitura, escrita ou remoção dos arquivos de instalação.
/// Armazena: variantes `UnsupportedExePath`, `NotOurs` e `Io` | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DesktopError {
    /// O caminho do executável não pode ser representado com segurança no comando `Exec`.
    #[error("unsupported executable path for a .desktop entry: {0}")]
    UnsupportedExePath(String),
    /// O arquivo já existe, mas não contém o marcador que o identifica como instalado pelo app.
    #[error("{0} already exists and was not created by lx-snippingtool; nothing was changed")]
    NotOurs(PathBuf),
    /// Uma operação de entrada e saída falhou para o caminho indicado.
    #[error("{0}")]
    Io(String),
}

/// Resultado da instalação, com os caminhos usados e o estado da escrita do ícone.
/// Armazena: `paths` e `icon_written` | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallReport {
    /// Caminhos do `.desktop` e do ícone.
    pub paths: DesktopPaths,
    /// Indica se o ícone foi gravado ou preservado por ser diferente e alheio.
    pub icon_written: bool,
}

/// Resultado da remoção, separando arquivos apagados e preservados.
/// Armazena: `removed` e `kept` | Principais métodos: `Default::default`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UninstallReport {
    /// Arquivos instalados pelo app que foram removidos, na ordem `.desktop` e depois ícone.
    pub removed: Vec<PathBuf>,
    /// Arquivos existentes que foram preservados por não serem seus, na mesma ordem.
    pub kept: Vec<PathBuf>,
}

/// Resolve o diretório de dados do usuário a partir de `XDG_DATA_HOME` e `HOME`.
/// Input: `get`, leitor dos valores de ambiente | Output: diretório absoluto, ou `None` se indisponível.
pub fn user_data_home(get: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    if let Some(path) = get("XDG_DATA_HOME")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
    {
        return Some(path);
    }

    get("HOME")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .map(|home| home.join(".local/share"))
}

/// Calcula os caminhos do `.desktop` e do ícone dentro de um diretório de dados.
/// Input: `data_home` com o diretório de dados do usuário | Output: `DesktopPaths` corresponding.
pub fn desktop_paths(data_home: &Path) -> DesktopPaths {
    DesktopPaths {
        desktop_file: data_home
            .join("applications")
            .join(format!("{APP_ID}.desktop")),
        icon_file: data_home
            .join("icons/hicolor/scalable/apps")
            .join(format!("{APP_ID}.svg")),
    }
}

/// Converte o caminho do executável no primeiro argumento de um comando `Exec`.
/// Input: `exe` com o caminho do executável | Output: comando escapado ou `UnsupportedExePath`.
pub fn desktop_exec_arg(exe: &Path) -> Result<String, DesktopError> {
    let value = exe
        .to_str()
        .ok_or_else(|| DesktopError::UnsupportedExePath(exe.to_string_lossy().into_owned()))?;
    if value.is_empty()
        || value.chars().any(|character| {
            matches!(
                character,
                '"' | '`' | '$' | '\\' | '%' | '\'' | '\n' | '\r' | '\t'
            )
        })
    {
        return Err(DesktopError::UnsupportedExePath(value.to_string()));
    }

    if value.contains(' ') {
        Ok(format!("\"{value}\""))
    } else {
        Ok(value.to_string())
    }
}

/// Renderiza a entrada `.desktop`, incluindo ações e, quando pedido, o marcador de instalação.
/// Input: `exec` com o executável e `installed` para o marcador | Output: texto completo do `.desktop`.
pub fn render_desktop_entry(exec: &str, installed: bool) -> String {
    let mime_types = DESKTOP_MIME_TYPES
        .iter()
        .map(|mime| format!("{mime};"))
        .collect::<String>();
    let marker = if installed {
        format!("{INSTALL_MARKER}\n")
    } else {
        String::new()
    };

    format!(
        r#"[Desktop Entry]
Type=Application
Name=Snipping Tool
Name[pt_BR]=Ferramenta de Captura
GenericName=Screen Capture & Annotation
GenericName[pt_BR]=Captura e anotação de tela
Comment=Capture, annotate, and redact screen snips
Comment[pt_BR]=Capture, anote e oculte partes da tela
Exec={exec} --home %f
Icon={APP_ID}
Terminal=false
Categories=Utility;Graphics;
Keywords=screenshot;snip;capture;annotation;redact;
Keywords[pt_BR]=captura;tela;recorte;anotação;ocultar;
MimeType={mime_types}
StartupWMClass=lx-snippingtool
Actions=NewSnip;History;Settings;
{marker}
[Desktop Action NewSnip]
Name=New Snip
Name[pt_BR]=Nova captura
Exec={exec} --mode rect

[Desktop Action History]
Name=Snip History
Name[pt_BR]=Histórico de capturas
Exec={exec} --history

[Desktop Action Settings]
Name=Settings
Name[pt_BR]=Ajustes
Exec={exec} --settings
"#
    )
}

/// Verifica se alguma linha aparada contém exatamente o marcador de instalação do app.
/// Input: `contents` com o texto do `.desktop` | Output: `true` quando o marcador está presente.
pub fn is_installed_by_us(contents: &str) -> bool {
    contents.lines().any(|line| line.trim() == INSTALL_MARKER)
}

/// Converte um erro de E/S em `DesktopError` com o caminho da operação.
/// Input: `path` do arquivo e `err` do erro de E/S | Output: `DesktopError::Io`.
fn io_error(path: &Path, err: &std::io::Error) -> DesktopError {
    DesktopError::Io(format!("{}: {err}", path.display()))
}

/// Grava um arquivo por escrita em temporário no mesmo diretório e renomeação atômica.
/// Input: `path` de destino e `bytes` do conteúdo | Output: efeito de gravação ou erro de E/S.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), DesktopError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|err| io_error(parent, &err))?;
    }

    let file_name = path
        .file_name()
        .ok_or_else(|| DesktopError::Io(format!("{}: nome de arquivo ausente", path.display())))?;
    let mut temporary_name = OsString::from(".");
    temporary_name.push(file_name);
    temporary_name.push(format!(".tmp-{}", std::process::id()));
    let temporary = path.with_file_name(temporary_name);

    if let Err(err) = std::fs::write(&temporary, bytes) {
        let _ = std::fs::remove_file(&temporary);
        return Err(io_error(&temporary, &err));
    }
    if let Err(err) = std::fs::rename(&temporary, path) {
        let _ = std::fs::remove_file(&temporary);
        return Err(io_error(path, &err));
    }
    Ok(())
}

/// Lê um arquivo opcional, tratando apenas a ausência como `None`.
/// Input: `path` do arquivo | Output: bytes, `None` se ausente ou erro de E/S.
fn read_optional(path: &Path) -> Result<Option<Vec<u8>>, DesktopError> {
    match std::fs::read(path) {
        Ok(contents) => Ok(Some(contents)),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(io_error(path, &err)),
    }
}

/// Instala ou atualiza o `.desktop` e o ícone sem sobrescrever arquivos alheios.
/// Input: `data_home`, `exe` e `icon_svg` | Output: `InstallReport` ou erro antes de qualquer escrita de validação.
pub fn install_desktop_files(
    data_home: &Path,
    exe: &Path,
    icon_svg: &[u8],
) -> Result<InstallReport, DesktopError> {
    let exec = desktop_exec_arg(exe)?;
    let paths = desktop_paths(data_home);

    if let Some(contents) = read_optional(&paths.desktop_file)? {
        if !is_installed_by_us(&String::from_utf8_lossy(&contents)) {
            return Err(DesktopError::NotOurs(paths.desktop_file));
        }
    }

    let icon_written = match read_optional(&paths.icon_file)? {
        Some(existing) if existing != icon_svg => false,
        _ => {
            write_atomic(&paths.icon_file, icon_svg)?;
            true
        }
    };

    write_atomic(
        &paths.desktop_file,
        render_desktop_entry(&exec, true).as_bytes(),
    )?;

    Ok(InstallReport {
        paths,
        icon_written,
    })
}

/// Remove somente o `.desktop` e o ícone que pertencem à instalação do app.
/// Input: `data_home` e `icon_svg` esperado | Output: `UninstallReport` com removidos e preservados.
pub fn uninstall_desktop_files(
    data_home: &Path,
    icon_svg: &[u8],
) -> Result<UninstallReport, DesktopError> {
    let paths = desktop_paths(data_home);
    let mut report = UninstallReport::default();

    if let Some(contents) = read_optional(&paths.desktop_file)? {
        if is_installed_by_us(&String::from_utf8_lossy(&contents)) {
            std::fs::remove_file(&paths.desktop_file)
                .map_err(|err| io_error(&paths.desktop_file, &err))?;
            report.removed.push(paths.desktop_file.clone());
        } else {
            report.kept.push(paths.desktop_file.clone());
        }
    }

    if let Some(contents) = read_optional(&paths.icon_file)? {
        if contents == icon_svg {
            std::fs::remove_file(&paths.icon_file)
                .map_err(|err| io_error(&paths.icon_file, &err))?;
            report.removed.push(paths.icon_file.clone());
        } else {
            report.kept.push(paths.icon_file.clone());
        }
    }

    Ok(report)
}
