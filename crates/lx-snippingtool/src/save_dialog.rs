//! Módulo: `save_dialog`
//! Objetivos: Abrir o diálogo "Salvar" já preenchido com a pasta, o nome e o filtro de formato das
//! preferências do usuário e gravar a imagem anotada no caminho devolvido pelo portal XDG, mantendo
//! o diálogo antigo como recuo quando o portal não aceita as opções.
//! Principais itens: `save_with_preferences`, `platform_save_dir` e `request` (apenas no Linux).
//! Última alteração: 2026-12-21

use std::path::PathBuf;

use lx_snip_core::config::AppConfig;
use lx_snip_core::scene::AnnotationScene;
#[cfg(target_os = "linux")]
use tracing::warn;

#[cfg(target_os = "linux")]
use ashpd::desktop::file_chooser::SaveFileRequest;
#[cfg(target_os = "linux")]
use lx_snip_core::config::ImageFormat;

/// Abre "Salvar" já com pasta, nome e formato das preferências e grava a imagem anotada.
/// Input: pixels base, dimensões, cena e `AppConfig` | Output: caminho salvo, `None` se cancelado.
///
/// No Linux a pasta e o nome sugeridos vêm de `lx_snip_core::save_plan::suggest_save` e o diálogo é
/// o portal XDG `org.freedesktop.portal.FileChooser`; se o portal estiver indisponível ou recusar as
/// opções, o recuo é `crate::editor::save_as_via_portal`. Em outras plataformas o diálogo não usa as
/// preferências nesta etapa.
#[cfg(target_os = "linux")]
pub async fn save_with_preferences(
    base_rgba: Vec<u8>,
    width: u32,
    height: u32,
    scene: AnnotationScene,
    config: AppConfig,
) -> Result<Option<PathBuf>, String> {
    let stamp = crate::local_clock::now_stamp();
    let platform = platform_save_dir();
    let suggestion =
        lx_snip_core::save_plan::suggest_save(&config, platform.as_deref(), &stamp, |path| {
            path.exists()
        });

    // A pasta só é oferecida ao portal depois de existir no disco.
    let folder = match &suggestion.dir {
        Some(dir) => match std::fs::create_dir_all(dir) {
            Ok(()) => Some(dir.clone()),
            Err(err) => {
                warn!(error = %err, dir = %dir.display(), "não foi possível criar a pasta de salvamento");
                None
            }
        },
        None => None,
    };

    let mut builder = request(&suggestion.file_name, config.image_format);
    if let Some(dir) = folder {
        builder = match builder.current_folder(&dir) {
            Ok(builder) => builder,
            Err(err) => {
                warn!(error = %err, dir = %dir.display(), "pasta recusada; abrindo o diálogo sem pasta");
                request(&suggestion.file_name, config.image_format)
            }
        };
    }

    let sent = builder.send().await;
    let files = match sent {
        Ok(files) => files,
        Err(err) => {
            warn!(error = %err, "portal indisponível ou opções recusadas; usando o diálogo padrão");
            return crate::editor::save_as_via_portal(base_rgba, width, height, scene).await;
        }
    };

    let chosen_files = match files.response() {
        Ok(files) => files,
        Err(ashpd::Error::Response(ashpd::desktop::ResponseError::Cancelled)) => return Ok(None),
        Err(err) => return Err(err.to_string()),
    };
    let Some(uri) = chosen_files.uris().first() else {
        return Ok(None);
    };
    let chosen = uri
        .to_file_path()
        .map_err(|()| format!("portal returned non-file URI: {uri}"))?;

    let (path, format) =
        lx_snip_core::save_plan::export_for_chosen_path(&chosen, &config, |candidate| {
            candidate.exists()
        });
    let encoded =
        lx_snip_core::export::render_and_export(&base_rgba, width, height, &scene, format)
            .map_err(|err| err.to_string())?;
    std::fs::write(&path, encoded).map_err(|err| err.to_string())?;
    Ok(Some(path))
}

/// Abre o diálogo "Salvar" sem aplicar as preferências do usuário.
/// Input: pixels base, dimensões, cena e `AppConfig` (não usado fora do Linux) |
/// Output: caminho salvo, `None` se cancelado.
///
/// No Windows o diálogo `GetSaveFileNameW` e, nas demais plataformas, o recuo neutro seguem sem
/// mudança: a pasta, o nome e o formato das preferências só são aplicados no portal XDG.
#[cfg(not(target_os = "linux"))]
pub async fn save_with_preferences(
    base_rgba: Vec<u8>,
    width: u32,
    height: u32,
    scene: AnnotationScene,
    _config: AppConfig,
) -> Result<Option<PathBuf>, String> {
    crate::editor::save_as_via_portal(base_rgba, width, height, scene).await
}

/// Resolve a pasta padrão de capturas da plataforma a partir dos diretórios do usuário.
/// Input: nenhum | Output: a pasta `Screenshots` de `Imagens`/`Pictures`, ou `None` quando o sistema
/// não informa os diretórios do usuário.
#[cfg(target_os = "linux")]
fn platform_save_dir() -> Option<PathBuf> {
    let dirs = directories::UserDirs::new()?;
    lx_snip_core::save_plan::default_save_dir(dirs.picture_dir(), Some(dirs.home_dir()))
}

/// Monta a requisição do diálogo "Salvar" com o nome sugerido e os dois filtros de formato.
/// Input: `file_name` com o nome sugerido e `format` com o formato de imagem preferido |
/// Output: `SaveFileRequest` com o filtro da preferência como filtro atual.
#[cfg(target_os = "linux")]
fn request(file_name: &str, format: ImageFormat) -> SaveFileRequest {
    use ashpd::desktop::file_chooser::{FileFilter, SelectedFiles};

    let png = FileFilter::new("Imagem PNG").glob("*.png");
    let jpeg = FileFilter::new("Imagem JPEG").glob("*.jpg").glob("*.jpeg");
    // O filtro da preferência vem primeiro e é o atual; o outro fica disponível na lista.
    let (preferred, other) = match format {
        ImageFormat::Png => (png.clone(), jpeg),
        ImageFormat::Jpeg => (jpeg, png),
    };

    SelectedFiles::save_file()
        .title("Salvar captura")
        .modal(true)
        .current_name(file_name)
        .filter(preferred.clone())
        .filter(other)
        .current_filter(preferred)
}
