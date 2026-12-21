//! Módulo: `image_sources`
//! Objetivos: Trazer imagens de fora do fluxo de captura para a tela inicial: abrir arquivo e
//! escolher pasta pelos portais XDG do Linux e ler a área de transferência (`wl-clipboard-rs` no
//! Wayland e `x11rb` no X11/XWayland), decodificando tudo com `lx_snip_core::import` e traduzindo
//! falhas em mensagens para o usuário.
//! Principais itens: `UNAVAILABLE`, `open_file_supported`, `paste_supported`, `pick_image_file`,
//! `pick_folder`, `read_image_file`, `read_clipboard_image` e `describe_import_error`.
//! Última alteração: 2026-12-21

use std::io::Read;
use std::path::{Path, PathBuf};

use lx_snip_core::import::{decode_image, ImportError, ImportedImage, MAX_IMPORT_BYTES};

#[cfg(target_os = "linux")]
use tracing::warn;

/// Motivo exibido quando a ação não está disponível na plataforma.
pub const UNAVAILABLE: &str = "Indisponível nesta plataforma nesta versão.";

/// Indica se "Abrir arquivo" está disponível nesta plataforma (Linux: portal).
/// Input: nenhum | Output: `true` no Linux, `false` nas demais plataformas.
pub fn open_file_supported() -> bool {
    cfg!(target_os = "linux")
}

/// Indica se "Colar" está disponível nesta plataforma.
/// Input: nenhum | Output: `true` no Linux, `false` nas demais plataformas.
pub fn paste_supported() -> bool {
    cfg!(target_os = "linux")
}

/// Abre o seletor de imagens do portal XDG, filtrando PNG e JPEG nos nomes de arquivo.
/// Input: nenhum | Output: `Ok(Some(caminho))`, `Ok(None)` ao cancelar ou `Err` com a mensagem.
///
/// A extensão do arquivo escolhido não é filtrada: quem decide se é uma imagem aceitada é
/// `decode_image`, para aceitar também arquivos sem extensão.
#[cfg(target_os = "linux")]
pub async fn pick_image_file() -> Result<Option<PathBuf>, String> {
    use ashpd::desktop::file_chooser::FileFilter;

    let filter = FileFilter::new("Imagens PNG ou JPEG")
        .mimetype("image/png")
        .mimetype("image/jpeg")
        .glob("*.png")
        .glob("*.jpg")
        .glob("*.jpeg");
    pick_via_portal("Abrir imagem", false, Some(filter)).await
}

/// Informa que não há seletor de imagens fora do Linux, onde não existe portal XDG.
/// Input: nenhum | Output: `Err` com `UNAVAILABLE`.
#[cfg(not(target_os = "linux"))]
pub async fn pick_image_file() -> Result<Option<PathBuf>, String> {
    Err(UNAVAILABLE.to_string())
}

/// Informa que não há seletor de pastas fora do Linux, onde não existe portal XDG.
/// Input: nenhum | Output: `Err` com `UNAVAILABLE`.
#[cfg(not(target_os = "linux"))]
pub async fn pick_folder() -> Result<Option<PathBuf>, String> {
    Err(UNAVAILABLE.to_string())
}

/// Abre o seletor de pastas do portal XDG, sem filtros de arquivo.
/// Input: nenhum | Output: `Ok(Some(caminho))`, `Ok(None)` ao cancelar ou `Err` com a mensagem.
#[cfg(target_os = "linux")]
pub async fn pick_folder() -> Result<Option<PathBuf>, String> {
    pick_via_portal("Escolher pasta de salvamento", true, None).await
}

/// Abre o seletor de arquivos do portal com as opções comuns às duas ações da tela inicial.
/// Input: `title`, `directory` e o filtro opcional | Output: caminho escolhido, `None` ou erro.
#[cfg(target_os = "linux")]
async fn pick_via_portal(
    title: &str,
    directory: bool,
    filter: Option<ashpd::desktop::file_chooser::FileFilter>,
) -> Result<Option<PathBuf>, String> {
    use ashpd::desktop::file_chooser::SelectedFiles;

    let request = SelectedFiles::open_file()
        .title(title)
        .modal(true)
        .multiple(false)
        .directory(directory);
    let request = match filter {
        Some(filter) => request.filter(filter),
        None => request,
    };
    let chosen = match request.send().await.map_err(pick_failed)?.response() {
        Ok(files) => files,
        Err(ashpd::Error::Response(ashpd::desktop::ResponseError::Cancelled)) => return Ok(None),
        Err(err) => return Err(pick_failed(err)),
    };
    let Some(uri) = chosen.uris().first() else {
        return Ok(None);
    };
    match uri.to_file_path() {
        Ok(path) => Ok(Some(path)),
        Err(()) => Err("O arquivo escolhido não é local.".to_string()),
    }
}

/// Converte a falha de envio do pedido ao portal em mensagem para o usuário.
/// Input: `err` do portal | Output: mensagem em português.
#[cfg(target_os = "linux")]
fn pick_failed(err: ashpd::Error) -> String {
    format!("Não foi possível abrir o seletor de arquivos: {err}")
}

/// Lê o arquivo de imagem escolhido e o decodifica em RGBA8.
/// Input: `path` do arquivo | Output: `ImportedImage` ou mensagem para o usuário.
///
/// A leitura acontece fora da thread do runtime; arquivos maiores que `MAX_IMPORT_BYTES` são
/// recusados antes de serem lidos.
pub async fn read_image_file(path: PathBuf) -> Result<ImportedImage, String> {
    let probe = path.clone();
    let bytes = tokio::task::spawn_blocking(move || read_file_bytes(&path))
        .await
        .map_err(|e| read_failed(&probe, &e.to_string()))?
        .map_err(|e| read_failed(&probe, &e))?;
    decode_image(&bytes).map_err(|e| describe_import_error(&e))
}

/// Lê os bytes do arquivo, recusando antes os arquivos grandes demais.
/// Input: `path` do arquivo | Output: os bytes lidos ou a mensagem de erro.
fn read_file_bytes(path: &Path) -> Result<Vec<u8>, String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() > MAX_IMPORT_BYTES as u64 {
        return Err("Arquivo grande demais.".to_string());
    }
    std::fs::read(path).map_err(|e| e.to_string())
}

/// Monta a mensagem de falha de leitura de um arquivo.
/// Input: `path` do arquivo e `reason` com o motivo | Output: mensagem em português.
fn read_failed(path: &Path, reason: &str) -> String {
    format!("Não foi possível ler {}: {reason}", path.display())
}

/// Converte uma falha do núcleo na mensagem exibida na tela inicial.
/// Input: `err` de `decode_image` | Output: texto em português para o usuário.
fn describe_import_error(err: &ImportError) -> String {
    match err {
        ImportError::Empty => "Não há imagem.".to_string(),
        ImportError::TooManyBytes(_) => "Arquivo grande demais.".to_string(),
        ImportError::TooLarge { width, height } => {
            format!("Imagem grande demais ({width}×{height}).")
        }
        ImportError::Decode(_) => {
            "Formato não suportado ou arquivo corrompido (use PNG ou JPEG).".to_string()
        }
    }
}

/// Cola a imagem da área de transferência e a decodifica em RGBA8.
/// Input: nenhum | Output: `ImportedImage` ou mensagem para o usuário.
pub async fn read_clipboard_image() -> Result<ImportedImage, String> {
    #[cfg(target_os = "linux")]
    {
        let bytes = tokio::task::spawn_blocking(read_clipboard_png_blocking)
            .await
            .map_err(|e| format!("Não foi possível ler a área de transferência: {e}"))??;
        decode_image(&bytes).map_err(|e| describe_import_error(&e))
    }
    #[cfg(not(target_os = "linux"))]
    Err(UNAVAILABLE.to_string())
}

/// Resultado de uma tentativa de leitura da área de transferência pelo caminho Wayland.
/// Armazena: `Done` com a resposta definitiva e `Retry` quando vale tentar o X11 |
/// Principais métodos: nenhum (tipo de dados).
#[cfg(target_os = "linux")]
#[derive(Debug)]
enum PasteAttempt {
    /// Resposta definitiva: os bytes PNG ou a mensagem final para o usuário.
    Done(Result<Vec<u8>, String>),
    /// O caminho Wayland não se aplica; tente o X11/XWayland.
    Retry,
}

/// Verifica pelas variáveis de ambiente se a sessão atual é GNOME (onde falta `wlr-data-control`).
/// Input: nenhum | Output: `true` se `XDG_CURRENT_DESKTOP` contém `GNOME`.
#[cfg(target_os = "linux")]
fn is_gnome_session() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP")
        .map(|d| d.to_ascii_uppercase().contains("GNOME"))
        .unwrap_or(false)
}

/// Informa se há compositor Wayland fora do GNOME, caso em que `wl-clipboard-rs` é tentado primeiro.
/// Input: nenhum | Output: `true` quando existe `WAYLAND_DISPLAY` e o desktop não é GNOME.
#[cfg(target_os = "linux")]
fn is_wayland_session() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some() && !is_gnome_session()
}

/// Mensagem exibida quando a área de transferência não tem PNG.
#[cfg(target_os = "linux")]
const NO_PNG: &str = "A área de transferência não contém uma imagem PNG.";

/// Mensagem exibida quando o servidor não responde no prazo esperado.
#[cfg(target_os = "linux")]
const NO_REPLY: &str = "A área de transferência não respondeu.";

/// Lê o PNG da área de transferência, preferindo o Wayland e recaindo no X11/XWayland.
/// Input: nenhum | Output: os bytes PNG ou a mensagem para o usuário.
#[cfg(target_os = "linux")]
fn read_clipboard_png_blocking() -> Result<Vec<u8>, String> {
    if is_wayland_session() {
        match read_png_wayland() {
            PasteAttempt::Done(res) => return res,
            PasteAttempt::Retry => {}
        }
    }
    read_png_x11()
}

/// Tenta ler `image/png` da área de transferência pelo protocolo de clipboard do Wayland.
/// Input: nenhum | Output: `Done` com a resposta ou `Retry` para o X11.
#[cfg(target_os = "linux")]
fn read_png_wayland() -> PasteAttempt {
    use wl_clipboard_rs::paste::{get_contents, ClipboardType, MimeType, Seat};

    let requested = get_contents(
        ClipboardType::Regular,
        Seat::Unspecified,
        MimeType::Specific("image/png"),
    );
    match requested {
        Ok((pipe, _)) => {
            let mut buf = Vec::new();
            match pipe.take(MAX_IMPORT_BYTES as u64 + 1).read_to_end(&mut buf) {
                Ok(_) if buf.len() > MAX_IMPORT_BYTES => {
                    PasteAttempt::Done(Err("Imagem grande demais.".to_string()))
                }
                Ok(_) => PasteAttempt::Done(Ok(buf)),
                Err(err) => {
                    warn!(error = %err, "falha ao ler o pipe do clipboard Wayland");
                    PasteAttempt::Retry
                }
            }
        }
        Err(wl_clipboard_rs::paste::Error::NoMimeType)
        | Err(wl_clipboard_rs::paste::Error::ClipboardEmpty) => {
            PasteAttempt::Done(Err(NO_PNG.to_string()))
        }
        Err(err) => {
            warn!(error = %err, "wl-clipboard-rs indisponível; usando X11/XWayland");
            PasteAttempt::Retry
        }
    }
}

/// Prazo, em milissegundos, esperado de cada resposta do servidor X11.
#[cfg(target_os = "linux")]
const X11_TIMEOUT_MS: u64 = 2_000;

/// Intervalo entre as sondagens de evento do X11.
#[cfg(target_os = "linux")]
const X11_POLL_INTERVAL_MS: u64 = 10;

/// Lê o PNG da área de transferência pelo X11 (incluindo a ponte do Mutter no GNOME Wayland).
/// Input: nenhum | Output: os bytes PNG ou a mensagem para o usuário.
#[cfg(target_os = "linux")]
fn read_png_x11() -> Result<Vec<u8>, String> {
    use x11rb::connection::Connection as X11Connection;
    use x11rb::protocol::xproto::{
        ConnectionExt as XprotoExt, CreateWindowAux, EventMask, WindowClass,
    };
    use x11rb::rust_connection::RustConnection;

    let (conn, screen_num) = RustConnection::connect(None).map_err(x11_error)?;
    let screen = &conn.setup().roots[screen_num];
    let win = conn.generate_id().map_err(x11_error)?;
    conn.create_window(
        x11rb::COPY_DEPTH_FROM_PARENT,
        win,
        screen.root,
        0,
        0,
        1,
        1,
        0,
        WindowClass::INPUT_OUTPUT,
        x11rb::COPY_FROM_PARENT,
        &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE),
    )
    .map_err(x11_error)?;

    let res = request_png_selection(&conn, win);
    let _ = conn.destroy_window(win);
    let _ = conn.flush();
    res
}

/// Converte a seleção para `image/png` na janela temporária e coleta a propriedade resultante.
/// Input: `conn` e `win` da janela temporária | Output: os bytes PNG ou a mensagem para o usuário.
#[cfg(target_os = "linux")]
fn request_png_selection(
    conn: &x11rb::rust_connection::RustConnection,
    win: u32,
) -> Result<Vec<u8>, String> {
    use x11rb::connection::Connection as X11Connection;
    use x11rb::protocol::xproto::ConnectionExt as XprotoExt;

    let clipboard = intern_atom(conn, b"CLIPBOARD")?;
    let png = intern_atom(conn, b"image/png")?;
    let incr = intern_atom(conn, b"INCR")?;
    let property_name = intern_atom(conn, b"LX_SNIP_PASTE")?;

    conn.convert_selection(win, clipboard, png, property_name, x11rb::CURRENT_TIME)
        .map_err(x11_error)?;
    conn.flush().map_err(x11_error)?;

    let property = wait_selection_notify(conn, win)?;
    if property == x11rb::NONE {
        return Err(NO_PNG.to_string());
    }
    collect_property(conn, win, property_name, incr)
}

/// Resolve o átomo de um nome, criando-o se ainda não existir.
/// Input: `conn` e `name` em bytes | Output: o átomo ou a mensagem de erro.
#[cfg(target_os = "linux")]
fn intern_atom(conn: &x11rb::rust_connection::RustConnection, name: &[u8]) -> Result<u32, String> {
    use x11rb::protocol::xproto::ConnectionExt as XprotoExt;

    conn.intern_atom(false, name)
        .map_err(x11_error)?
        .reply()
        .map(|reply| reply.atom)
        .map_err(x11_error)
}

/// Converte um erro do `x11rb` em mensagem para o usuário.
/// Input: `err` do X11 | Output: mensagem em português.
#[cfg(target_os = "linux")]
fn x11_error(err: impl std::fmt::Display) -> String {
    format!("Área de transferência indisponível: {err}")
}

/// Espera o `SelectionNotify` da conversão pedida, com prazo de 2 s.
/// Input: `conn` e `win` | Output: o átomo da propriedade gravada, ou a mensagem de erro.
#[cfg(target_os = "linux")]
fn wait_selection_notify(
    conn: &x11rb::rust_connection::RustConnection,
    win: u32,
) -> Result<u32, String> {
    use x11rb::connection::Connection as X11Connection;
    use x11rb::protocol::Event;

    let deadline = deadline_now();
    loop {
        match conn.poll_for_event().map_err(x11_error)? {
            Some(Event::SelectionNotify(ev)) if ev.requestor == win => return Ok(ev.property),
            Some(_) => {
                if expired(deadline) {
                    return Err(NO_REPLY.to_string());
                }
            }
            None => {
                if expired(deadline) {
                    return Err(NO_REPLY.to_string());
                }
                std::thread::sleep(std::time::Duration::from_millis(X11_POLL_INTERVAL_MS));
            }
        }
    }
}

/// Lê a propriedade gravada, seguindo o protocolo INCR quando o servidor usa transferência
/// incremental.
/// Input: `conn`, `win`, o átomo `prop` e o átomo `incr` | Output: os bytes PNG ou erro.
#[cfg(target_os = "linux")]
fn collect_property(
    conn: &x11rb::rust_connection::RustConnection,
    win: u32,
    prop: u32,
    incr: u32,
) -> Result<Vec<u8>, String> {
    use x11rb::connection::Connection as X11Connection;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as XprotoExt};

    let reply = conn
        .get_property(false, win, prop, AtomEnum::ANY, 0, max_property_len())
        .map_err(x11_error)?
        .reply()
        .map_err(x11_error)?;
    if reply.type_ == incr {
        conn.delete_property(win, prop).map_err(x11_error)?;
        conn.flush().map_err(x11_error)?;
        return read_incr_chunks(conn, win, prop);
    }
    conn.delete_property(win, prop).map_err(x11_error)?;
    Ok(reply.value)
}

/// Limite de bytes por requisição de propriedade, conservador para não estourar `i64`.
#[cfg(target_os = "linux")]
fn max_property_len() -> u32 {
    u32::MAX / 4
}

/// Coleta os pedaços de uma transferência INCR até o valor vazio final.
/// Input: `conn`, `win` e o átomo `prop` | Output: os bytes acumulados ou erro.
#[cfg(target_os = "linux")]
fn read_incr_chunks(
    conn: &x11rb::rust_connection::RustConnection,
    win: u32,
    prop: u32,
) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    loop {
        wait_property_notify(conn, win, prop)?;
        let chunk = read_property_chunk(conn, win, prop)?;
        if chunk.is_empty() {
            return Ok(out);
        }
        out.extend_from_slice(&chunk);
        if out.len() > MAX_IMPORT_BYTES {
            return Err("Imagem grande demais.".to_string());
        }
    }
}

/// Lê um pedaço da propriedade INCR.
/// Input: `conn`, `win` e o átomo `prop` | Output: os bytes do pedaço ou erro.
#[cfg(target_os = "linux")]
fn read_property_chunk(
    conn: &x11rb::rust_connection::RustConnection,
    win: u32,
    prop: u32,
) -> Result<Vec<u8>, String> {
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as XprotoExt};

    conn.get_property(true, win, prop, AtomEnum::ANY, 0, max_property_len())
        .map_err(x11_error)?
        .reply()
        .map(|reply| reply.value)
        .map_err(x11_error)
}

/// Espera o `PropertyNotify` de novo valor da propriedade INCR, com prazo de 2 s.
/// Input: `conn`, `win` e o átomo `prop` | Output: `Ok(())` quando chega um pedaço ou erro.
#[cfg(target_os = "linux")]
fn wait_property_notify(
    conn: &x11rb::rust_connection::RustConnection,
    win: u32,
    prop: u32,
) -> Result<(), String> {
    use x11rb::connection::Connection as X11Connection;
    use x11rb::protocol::xproto::Property;
    use x11rb::protocol::Event;

    let deadline = deadline_now();
    loop {
        match conn.poll_for_event().map_err(x11_error)? {
            Some(Event::PropertyNotify(ev)) if ev.atom == prop && ev.window == win => {
                if ev.state == Property::NEW_VALUE {
                    return Ok(());
                }
            }
            Some(_) => {
                if expired(deadline) {
                    return Err(NO_REPLY.to_string());
                }
            }
            None => {
                if expired(deadline) {
                    return Err(NO_REPLY.to_string());
                }
                std::thread::sleep(std::time::Duration::from_millis(X11_POLL_INTERVAL_MS));
            }
        }
    }
}

/// Instante que encerra a espera de uma resposta do servidor X11.
/// Input: nenhum | Output: instante 2 s à frente.
#[cfg(target_os = "linux")]
fn deadline_now() -> std::time::Instant {
    std::time::Instant::now() + std::time::Duration::from_millis(X11_TIMEOUT_MS)
}

/// Informa se o prazo de espera já passou.
/// Input: `deadline` do fim da espera | Output: `true` após o prazo.
#[cfg(target_os = "linux")]
fn expired(deadline: std::time::Instant) -> bool {
    std::time::Instant::now() > deadline
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Confirma os quatro textos exibidos quando a decodificação falha.
    /// Input: nenhum | Output: efeito colateral: asserções.
    #[test]
    fn describe_import_error_covers_all_variants() {
        assert_eq!(describe_import_error(&ImportError::Empty), "Não há imagem.");
        assert_eq!(
            describe_import_error(&ImportError::TooManyBytes(MAX_IMPORT_BYTES + 1)),
            "Arquivo grande demais."
        );
        assert_eq!(
            describe_import_error(&ImportError::TooLarge {
                width: 1,
                height: 2
            }),
            "Imagem grande demais (1×2)."
        );
        assert_eq!(
            describe_import_error(&ImportError::Decode("x".to_string())),
            "Formato não suportado ou arquivo corrompido (use PNG ou JPEG)."
        );
    }

    /// Confirma que as ações dependem apenas da plataforma de compilação.
    /// Input: nenhum | Output: efeito colateral: asserções.
    #[test]
    fn support_flags_follow_target_os() {
        assert_eq!(open_file_supported(), cfg!(target_os = "linux"));
        assert_eq!(paste_supported(), cfg!(target_os = "linux"));
    }

    /// Monta um PNG 2×2 em arquivo temporário e confere as dimensões decodificadas.
    /// Input: nenhum | Output: efeito colateral: asserções.
    #[tokio::test]
    async fn read_image_file_returns_dimensions() {
        let rgba = [
            0u8, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
        ];
        let bytes =
            lx_snip_core::export::encode_rgba(&rgba, 2, 2, lx_snip_core::export::ExportFormat::Png)
                .expect("png encoding");
        let path = std::env::temp_dir().join("lx-image-sources-2x2.png");
        std::fs::write(&path, bytes).expect("temp png");
        let image = read_image_file(path.clone()).await.expect("decode");
        assert_eq!((image.width, image.height), (2, 2));
        let _ = std::fs::remove_file(path);
    }

    /// Confirma a mensagem de formato não suportado para um arquivo de texto.
    /// Input: nenhum | Output: efeito colateral: asserções.
    #[tokio::test]
    async fn read_image_file_rejects_text() {
        let path = std::env::temp_dir().join("lx-image-sources-not-an-image.txt");
        std::fs::write(&path, b"not an image").expect("temp text");
        let err = read_image_file(path.clone())
            .await
            .expect_err("texto não é imagem");
        assert_eq!(
            err,
            "Formato não suportado ou arquivo corrompido (use PNG ou JPEG)."
        );
        let _ = std::fs::remove_file(path);
    }

    /// Confirma que um caminho inexistente rende mensagem de leitura.
    /// Input: nenhum | Output: efeito colateral: asserções.
    #[tokio::test]
    async fn read_image_file_reports_missing_path() {
        let missing = std::env::temp_dir().join("lx-image-sources-missing.png");
        let err = read_image_file(missing).await.expect_err("caminho ausente");
        assert!(err.starts_with("Não foi possível ler"));
    }
}
