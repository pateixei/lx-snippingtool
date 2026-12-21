//! Módulo: `local_clock`
//! Objetivos: Fornecer a data e a hora locais do instante atual para os nomes de arquivo das
//! capturas, convertendo o relógio do sistema em um `Stamp` já corrigido pelo deslocamento do fuso
//! local, com recuo para UTC quando o fuso não puder ser lido.
//! Principais itens: `now_stamp`, `unix_now_secs` e `local_utc_offset_secs`.
//! Última alteração: 2026-12-21

use std::time::{SystemTime, UNIX_EPOCH};

use lx_snip_core::save_plan::stamp_from_unix;
use lx_snip_core::settings::Stamp;

/// Data e hora locais de agora, para nomes de arquivo.
/// Input: nenhum | Output: `Stamp` local (UTC se o fuso não puder ser lido).
pub fn now_stamp() -> Stamp {
    stamp_from_unix(unix_now_secs(), local_utc_offset_secs())
}

/// Lê o instante atual do relógio do sistema em segundos desde o epoch Unix.
/// Input: nenhum | Output: segundos desde `1970-01-01T00:00:00Z`; `i64::MAX` quando o valor estoura
/// e valor negativo quando o relógio está antes do epoch.
fn unix_now_secs() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(duration) => i64::try_from(duration.as_secs()).unwrap_or(i64::MAX),
        Err(err) => -i64::try_from(err.duration().as_secs()).unwrap_or(i64::MAX),
    }
}

/// Lê o deslocamento do fuso local em segundos a partir da saída de `date +%z`.
/// Input: nenhum | Output: deslocamento em segundos, ou `0` quando o comando falha ou devolve um
/// formato desconhecido, caso em que o nome de arquivo sai em UTC.
#[cfg(unix)]
fn local_utc_offset_secs() -> i32 {
    let raw = match std::process::Command::new("date").arg("+%z").output() {
        Ok(output) if output.status.success() => Some(output.stdout),
        Ok(_) => None,
        Err(_) => None,
    };
    match raw.and_then(|stdout| {
        lx_snip_core::save_plan::parse_utc_offset(&String::from_utf8_lossy(&stdout))
    }) {
        Some(offset) => offset,
        None => {
            tracing::warn!("fuso local indisponível; usando UTC");
            0
        }
    }
}

/// Devolve o deslocamento do fuso local em segundos.
/// Input: nenhum | Output: `0`; no Windows o nome de arquivo sai em UTC nesta etapa, porque não há
/// leitura de fuso sem adicionar dependências de data e hora.
#[cfg(not(unix))]
fn local_utc_offset_secs() -> i32 {
    0
}
