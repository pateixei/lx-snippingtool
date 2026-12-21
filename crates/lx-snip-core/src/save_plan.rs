//! Módulo: `save_plan`
//! Objetivos: Planejar, sem relógio nem disco, onde e com que nome salvar uma captura: converter um
//! instante Unix com deslocamento UTC em `Stamp`, ler a saída de `date +%z`, escolher a pasta padrão
//! de screenshots, sugerir pasta e nome livres a partir das preferências, decidir o formato final do
//! caminho devolvido pelo diálogo "Salvar" e aplicar as regras de persistência do modo privado.
//! Principais itens: `stamp_from_unix`, `parse_utc_offset`, `default_save_dir`, `SaveSuggestion`,
//! `suggest_save`, `export_for_chosen_path`, `history_write_allowed` e `recents_visible`.
//! Última alteração: 2026-12-21

use std::path::{Path, PathBuf};

use crate::config::{AppConfig, DEFAULT_FILE_NAME_PATTERN};
use crate::export::ExportFormat;
use crate::settings::{file_name_with_extension, unique_path, Stamp};

/// Segundos do dia, base da decomposição de um instante em dia inteiro e resto do dia.
const SECS_PER_DAY: i64 = 86_400;

/// Segundos por hora, usados para separar hora do resto dentro do dia.
const SECS_PER_HOUR: i64 = 3_600;

/// Minutos por hora, usados para separar minuto e segundo dentro da hora.
const MINS_PER_HOUR: i64 = 60;

/// Dias da era de 400 anos no algoritmo de data civil.
const DAYS_PER_ERA: i64 = 146_097;

/// Dias do ciclo de 4 anos no ajuste dos anos bissextos.
const DAYS_PER_FOUR_YEARS: i64 = 1_460;

/// Dias do ciclo de 100 anos no ajuste dos anos bissextos.
const DAYS_PER_HUNDRED_YEARS: i64 = 36_524;

/// Dias do ciclo de 400 anos no ajuste dos anos bissextos.
const DAYS_PER_FOUR_HUNDRED_YEARS: i64 = 146_096;

/// Multiplicador que converte o dia do ano no índice do ciclo de 12 meses.
const MONTH_CYCLE_MULTIPLIER: i64 = 5;

/// Divisor que converte o dia do ano no índice do ciclo de 12 meses.
const MONTH_CYCLE_DIVISOR: i64 = 153;

/// Multiplicador que converte o índice do ciclo de 12 meses em dias.
const MONTH_DAYS_MULTIPLIER: i64 = 153;

/// Divisor que converte o índice do ciclo de 12 meses em dias.
const MONTH_DAYS_DIVISOR: i64 = 5;

/// Média de dias por ano no cálculo do ano dentro da era.
const DAYS_PER_YEAR: i64 = 365;

/// Dias que alinham o epoch civil ao início do ciclo do algoritmo.
const EPOCH_SHIFT_DAYS: i64 = 719_468;

/// Deslocamento de dias aplicado ao dia dentro do mês de março.
const MONTH_CYCLE_SHIFT: i64 = 2;

/// Índice do mês de março no ciclo de 12 meses começado em março.
const MONTH_CYCLE_BASE: i64 = 3;

/// Anos abrangidos por uma era de 400 anos do algoritmo de data civil.
const YEARS_PER_ERA: i64 = 400;

/// Máximo de horas aceito em um deslocamento UTC (`UTC+14`).
const MAX_OFFSET_HOURS: i32 = 14;

/// Máximo de minutos aceito em um deslocamento UTC.
const MAX_OFFSET_MINUTES: i32 = 59;

/// Segundos por hora na conversão do par `HH:MM` lido do comando.
const OFFSET_SECS_PER_HOUR: i32 = 3_600;

/// Segundos por minuto na conversão do par `HH:MM` lido do comando.
const OFFSET_SECS_PER_MINUTE: i32 = 60;

/// Nome de arquivo de último recurso quando nenhum padrão gera nome válido.
const LAST_RESORT_STEM: &str = "Snip";

/// Pasta padrão de capturas dentro de `Imagens`/`Pictures`.
const SCREENSHOTS_DIR: &str = "Screenshots";

/// Conversão de um instante Unix com deslocamento fixo em data e hora locais.
/// Input: `unix_secs` com os segundos desde o epoch (podem ser negativos) e `utc_offset_secs` com o
/// deslocamento em segundos | Output: `Stamp` com ano, mês, dia, hora, minuto e segundo locais.
///
/// A soma usa aritmética saturada e a decomposição usa `div_euclid`/`rem_euclid`, então não há
/// pânico nem overflow: instantes antes de 1970 funcionam (`-1` vira `1969-12-31 23:59:59`) e anos
/// fora de `u16` são limitados a `0` ou a `u16::MAX`.
pub fn stamp_from_unix(unix_secs: i64, utc_offset_secs: i32) -> Stamp {
    let local = unix_secs.saturating_add(i64::from(utc_offset_secs));
    let days = local.div_euclid(SECS_PER_DAY);
    let secs = local.rem_euclid(SECS_PER_DAY);
    let (year, month, day) = civil_from_days(days);
    Stamp {
        year,
        month,
        day,
        hour: small_u8(secs / SECS_PER_HOUR),
        minute: small_u8(secs % SECS_PER_HOUR / MINS_PER_HOUR),
        second: small_u8(secs % MINS_PER_HOUR),
    }
}

/// Converte um dia inteiro desde o epoch civil em data calendarizada.
/// Input: `days` com o dia desde 1970-01-01 (pode ser negativo) | Output: tupla
/// `(year, month, day)`, com o ano limitado a `u16` e mês e dia como `u8`.
///
/// Segue o algoritmo `civil_from_days` de Howard Hinnant, com toda a aritmética em `i64`.
fn civil_from_days(days: i64) -> (u16, u8, u8) {
    let z = days.saturating_add(EPOCH_SHIFT_DAYS);
    let era = z.div_euclid(DAYS_PER_ERA);
    let doe = z - era * DAYS_PER_ERA;
    let yoe = (doe - doe / DAYS_PER_FOUR_YEARS + doe / DAYS_PER_HUNDRED_YEARS
        - doe / DAYS_PER_FOUR_HUNDRED_YEARS)
        / DAYS_PER_YEAR;
    let year_in_era = yoe + era * YEARS_PER_ERA;
    let doy = doe - (DAYS_PER_YEAR * yoe + yoe / 4 - yoe / 100);
    let mp = (MONTH_CYCLE_MULTIPLIER * doy + MONTH_CYCLE_SHIFT) / MONTH_CYCLE_DIVISOR;
    let day = doy - (MONTH_DAYS_MULTIPLIER * mp + MONTH_CYCLE_SHIFT) / MONTH_DAYS_DIVISOR + 1;
    let month = if mp < 10 {
        mp + MONTH_CYCLE_BASE
    } else {
        mp - 9
    };
    let year = if month <= 2 {
        year_in_era + 1
    } else {
        year_in_era
    };
    (bounded_year(year), small_u8(month), small_u8(day))
}

/// Limita um ano civil ao intervalo representável por `u16`.
/// Input: `year` com o ano (pode ser negativo ou maior que 65535) | Output: `0` para ano negativo,
/// `u16::MAX` para ano acima de 65535 e o próprio ano nos demais casos.
fn bounded_year(year: i64) -> u16 {
    if year < 0 {
        0
    } else if year > i64::from(u16::MAX) {
        u16::MAX
    } else {
        u16::try_from(year).unwrap_or(0)
    }
}

/// Converte um valor pequeno não negativo em `u8`.
/// Input: `value` com o número a converter | Output: o valor como `u8` ou `0` quando não cabe.
fn small_u8(value: i64) -> u8 {
    u8::try_from(value).unwrap_or(0)
}

/// Lê um deslocamento UTC impresso por `date +%z`.
/// Input: `raw` com a saída bruta do comando (pode ter espaços e quebras de linha) | Output:
/// `Some` com o deslocamento em segundos ou `None` para qualquer outro formato.
///
/// Só `[+-]HHMM` (5 bytes) e `[+-]HH:MM` (6 bytes) são aceitos, com `HH <= 14` e `MM <= 59`. A
/// verificação de ASCII vem antes de qualquer fatiamento, então `"+0é0"` devolve `None` em vez de
/// entrar em pânico.
pub fn parse_utc_offset(raw: &str) -> Option<i32> {
    let raw = raw.trim();
    if !raw.is_ascii() {
        return None;
    }
    let bytes = raw.as_bytes();
    let sign: i32 = match bytes.first() {
        Some(b'+') => 1,
        Some(b'-') => -1,
        _ => return None,
    };
    let (hours, minutes) = match bytes.len() {
        5 => digit_quartet(&bytes[1..])?,
        6 if bytes[3] == b':' => {
            let hours = digit_pair(&bytes[1..3])?;
            let minutes = digit_pair(&bytes[4..6])?;
            (hours, minutes)
        }
        _ => return None,
    };
    if hours > MAX_OFFSET_HOURS || minutes > MAX_OFFSET_MINUTES {
        return None;
    }
    let total = hours * OFFSET_SECS_PER_HOUR + minutes * OFFSET_SECS_PER_MINUTE;
    sign.checked_mul(total)
}

/// Interpreta quatro bytes como os pares decimais de hora e minuto.
/// Input: `bytes` com quatro dígitos ASCII (`HHMM`) | Output: tupla `(HH, MM)` ou `None` se algum
/// byte não for dígito.
fn digit_quartet(bytes: &[u8]) -> Option<(i32, i32)> {
    let hours = digit_pair(&bytes[0..2])?;
    let minutes = digit_pair(&bytes[2..4])?;
    Some((hours, minutes))
}

/// Converte exatamente dois dígitos ASCII em um número.
/// Input: `bytes` com dois dígitos decimais | Output: `Some` com o valor de `0..=99` ou `None` se o
/// corte não trouxer dois bytes ou se algum deles não for dígito ASCII.
fn digit_pair(bytes: &[u8]) -> Option<i32> {
    let [first, second] = bytes else {
        return None;
    };
    let high = digit_value(*first)?;
    let low = digit_value(*second)?;
    Some(high * 10 + low)
}

/// Escolhe a pasta padrão de salvamento das capturas.
/// Input: `pictures_dir` com a pasta de imagens do usuário e `home_dir` com a pasta pessoal |
/// Output: `Screenshots` dentro de `pictures_dir`, ou a própria `home_dir`, ou `None` quando
/// nenhuma das duas é informada.
pub fn default_save_dir(pictures_dir: Option<&Path>, home_dir: Option<&Path>) -> Option<PathBuf> {
    if let Some(pictures) = pictures_dir {
        return Some(pictures.join(SCREENSHOTS_DIR));
    }
    home_dir.map(Path::to_path_buf)
}

/// Sugestão de pasta e de nome de arquivo para salvar uma captura.
/// Armazena: `dir`, a pasta escolhida (`None` quando não há pasta conhecida), e `file_name`, o nome
/// completo com extensão | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveSuggestion {
    /// Pasta onde a captura deve ser gravada, quando conhecida.
    pub dir: Option<PathBuf>,
    /// Nome de arquivo já único na pasta sugerida, com a extensão do formato escolhido.
    pub file_name: String,
}

/// Sugere pasta e nome de arquivo livres a partir das preferências e de um carimbo.
/// Input: `config` com as preferências, `platform_dir` com a pasta padrão da plataforma, `stamp`
/// com a data e hora locais e `exists`, predicado que informa se um caminho já existe |
/// Output: `SaveSuggestion` com a pasta escolhida e um nome que ainda não existe nessa pasta.
///
/// `save_dir` vale só quando não é vazio; o padrão salvo é usado com o padrão de nome das
/// preferências e, se esse padrão falhar, com `DEFAULT_FILE_NAME_PATTERN`. Sem pasta, `exists` não é
/// consultado e o nome sai sem contador.
pub fn suggest_save(
    config: &AppConfig,
    platform_dir: Option<&Path>,
    stamp: &Stamp,
    exists: impl Fn(&Path) -> bool,
) -> SaveSuggestion {
    let dir = match &config.save_dir {
        Some(dir) if !dir.as_os_str().is_empty() => Some(dir.clone()),
        _ => platform_dir.map(Path::to_path_buf),
    };
    let name = suggested_file_name(config, stamp);
    let file_name = match &dir {
        Some(dir) => unique_path(dir, &name, &exists)
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| name.clone()),
        None => name,
    };
    SaveSuggestion { dir, file_name }
}

/// Gera o nome de arquivo do carimbo usando o padrão salvo, com recursos em cadeia.
/// Input: `config` com o padrão e o formato e `stamp` com a data e hora | Output: nome completo com
/// extensão, do padrão salvo; senão do padrão padrão; senão `Snip.<extensão>`.
fn suggested_file_name(config: &AppConfig, stamp: &Stamp) -> String {
    let preferred = file_name_with_extension(&config.file_name_pattern, stamp, config.image_format);
    preferred
        .or_else(|_| {
            file_name_with_extension(DEFAULT_FILE_NAME_PATTERN, stamp, config.image_format)
        })
        .unwrap_or_else(|_| last_resort_file_name(config))
}

/// Monta o nome de arquivo mínimo usado quando todos os padrões falham.
/// Input: `config` com o formato escolhido | Output: `Snip.<extensão>` (por exemplo, `Snip.png`).
fn last_resort_file_name(config: &AppConfig) -> String {
    format!("{LAST_RESORT_STEM}.{}", config.image_format.extension())
}

/// Decide o caminho e o formato finais a partir do caminho escolhido no diálogo "Salvar".
/// Input: `chosen` com o caminho devolvido pelo diálogo, `config` com as preferências e `exists`,
/// predicado de existência | Output: tupla `(PathBuf, ExportFormat)` com o arquivo final e o formato.
///
/// Extensões `png`, `jpg` e `jpeg` (em qualquer caixa) são mantidas e o `exists` não é consultado: o
/// diálogo já confirmou a substituição. Qualquer outro caso acrescenta a extensão preferida ao texto
/// do caminho e troca por um nome livre se o resultado já existir.
pub fn export_for_chosen_path(
    chosen: &Path,
    config: &AppConfig,
    exists: impl Fn(&Path) -> bool,
) -> (PathBuf, ExportFormat) {
    let extension = chosen
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase);
    match extension.as_deref() {
        Some("png") => return (chosen.to_path_buf(), ExportFormat::Png),
        Some("jpg") | Some("jpeg") => {
            let quality = config.jpeg_quality.clamp(1, 100);
            return (chosen.to_path_buf(), ExportFormat::Jpeg { quality });
        }
        _ => {}
    }
    let appended = append_extension(chosen, config);
    let final_path = if exists(&appended) {
        unique_path(
            appended.parent().unwrap_or(Path::new("")),
            &file_name_of(&appended),
            &exists,
        )
    } else {
        appended
    };
    (final_path, config.export_format())
}

/// Acrescenta a extensão preferida ao final do texto do caminho escolhido.
/// Input: `chosen` com o caminho do diálogo e `config` com o formato escolhido | Output: `PathBuf`
/// com `"."` e a extensão acrescentadas, sem substituir extensão alguma (`shot.v2` vira
/// `shot.v2.png`).
fn append_extension(chosen: &Path, config: &AppConfig) -> PathBuf {
    let mut text = chosen.as_os_str().to_os_string();
    text.push(format!(".{}", config.image_format.extension()));
    PathBuf::from(text)
}

/// Extrai o nome de arquivo textual de um caminho.
/// Input: `path` com o caminho | Output: o nome como `String` ou, quando o caminho não tem nome, o
/// caminho inteiro em texto.
fn file_name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

/// Decide se a captura pode entrar no histórico em disco.
/// Input: `requested`, se o fluxo pediu para registrar o histórico, e `private`, se o modo privado
/// está ativo | Output: `true` apenas quando o registro foi pedido e o modo privado está desligado.
///
/// O modo privado não bloqueia salvar explicitamente nem copiar para a área de transferência: ele só
/// impede que o registro persista em disco.
pub fn history_write_allowed(requested: bool, private: bool) -> bool {
    requested && !private
}

/// Decide se a lista de capturas recentes fica visível na interface.
/// Input: `private` com o estado do modo privado | Output: `true` quando o modo privado está
/// desligado.
///
/// Assim como em `history_write_allowed`, o modo privado não bloqueia salvar nem copiar.
pub fn recents_visible(private: bool) -> bool {
    !private
}

/// Converte um único byte ASCII em seu valor decimal.
/// Input: `byte` com um caractere qualquer | Output: `Some(0..=9)` para dígitos decimais ou `None`
/// para qualquer outro byte.
fn digit_value(byte: u8) -> Option<i32> {
    byte.checked_sub(b'0')
        .map(i32::from)
        .filter(|d| (0..=9).contains(d))
}
