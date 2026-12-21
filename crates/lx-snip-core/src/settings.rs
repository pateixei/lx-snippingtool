//! Módulo: `settings`
//! Objetivos: Resolver, sem qualquer E/S, as preferências de lançamento (CLI > ponto de entrada >
//! preferências > padrão), gerar o nome de arquivo das capturas a partir de um padrão com tokens e
//! escolher caminhos de arquivo livres a partir de um predicado de existência fornecido pelo chamador.
//! Principais itens: `LaunchOverrides`, `EntryDefaults`, `LaunchSettings`, `resolve_launch`,
//! `MAX_FILE_NAME_CHARS`, `Stamp`, `FileNameError`, `render_file_name`,
//! `file_name_with_extension` e `unique_path`.
//! Última alteração: 2026-12-21

use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::config::{is_valid_delay, AppConfig, CaptureMode, ImageFormat, TimingPreference};
use crate::delivery::{AfterCapture, EntryPoint};

/// Atraso usado quando nenhum nível da precedência traz um valor válido.
const FALLBACK_DELAY_SECS: u8 = 0;

/// Limite de caracteres (`char`, não bytes) do nome sem extensão.
pub const MAX_FILE_NAME_CHARS: usize = 120;

/// Reunir as escolhas explícitas passadas pela linha de comando na abertura do app.
/// Armazena: `mode`, `delay_secs`, `timing`, `after` e `private`, todos opcionais |
/// Principais métodos: `Default::default` (todos os campos `None`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LaunchOverrides {
    /// Modo de captura exigido pela linha de comando.
    pub mode: Option<CaptureMode>,
    /// Atraso exigido pela linha de comando, em segundos.
    pub delay_secs: Option<u8>,
    /// Temporização exigida pela linha de comando.
    pub timing: Option<TimingPreference>,
    /// Destino após a captura exigido pela linha de comando.
    pub after: Option<AfterCapture>,
    /// Modo privado imposto pela linha de comando.
    pub private: Option<bool>,
}

/// Reunir os padrões que o ponto de entrada (janela, atalho ou menu) aplica à captura.
/// Armazena: `origin`, `mode`, `delay_secs`, `timing` e `after` |
/// Principais métodos: `Default::default` (campos opcionais `None` e `origin` `EntryPoint::Window`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EntryDefaults {
    /// Origem que disparou a captura.
    pub origin: EntryPoint,
    /// Modo de captura sugerido pelo ponto de entrada.
    pub mode: Option<CaptureMode>,
    /// Atraso sugerido pelo ponto de entrada, em segundos.
    pub delay_secs: Option<u8>,
    /// Temporização sugerida pelo ponto de entrada.
    pub timing: Option<TimingPreference>,
    /// Destino após a captura sugerido pelo ponto de entrada.
    pub after: Option<AfterCapture>,
}

/// Configuração de lançamento resolvida, pronta para ser aplicada sem novas decisões.
/// Armazena: `origin`, `mode`, `delay_secs`, `timing`, `after` e `private` |
/// Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaunchSettings {
    /// Origem que disparou a captura.
    pub origin: EntryPoint,
    /// Modo de captura escolhido.
    pub mode: CaptureMode,
    /// Atraso escolhido, em segundos (sempre um valor válido).
    pub delay_secs: u8,
    /// Temporização escolhida.
    pub timing: TimingPreference,
    /// Destino escolhido após a captura; `None` não grava a imagem em disco.
    pub after: Option<AfterCapture>,
    /// Modo privado escolhido.
    pub private: bool,
}

/// Data e hora locais já decompostas, fornecidas pelo chamador (sem relógio aqui).
/// Armazena: `year`, `month`, `day`, `hour`, `minute` e `second` |
/// Principais métodos: nenhum (tipo de dados).
/// Os valores não são validados: os campos são formatados como vierem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    /// Ano com quatro dígitos.
    pub year: u16,
    /// Mês do ano.
    pub month: u8,
    /// Dia do mês.
    pub day: u8,
    /// Hora do dia.
    pub hour: u8,
    /// Minuto da hora.
    pub minute: u8,
    /// Segundo do minuto.
    pub second: u8,
}

/// Enumera as falhas possíveis ao montar o nome de arquivo a partir de um padrão.
/// Armazena: variantes `UnknownToken` e `Empty` | Principais métodos: `Display`, `Error`.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FileNameError {
    /// Token entre chaves que não é reconhecido; guarda o texto entre `{` e `}`.
    #[error("unknown file name token: {{{0}}}")]
    UnknownToken(String),
    /// O nome ficou vazio depois do saneamento.
    #[error("file name is empty")]
    Empty,
}

/// Resolve as configurações de lançamento combinando linha de comando, ponto de entrada e preferências.
/// Input: `cli` com as escolhas da linha de comando, `entry` com os padrões do ponto de entrada e
/// `prefs` com as preferências salvas | Output: `LaunchSettings` resolvido, sem E/S e sem chamar
/// `sanitized`.
///
/// Precedência: linha de comando, ponto de entrada, preferências e por fim o padrão. O atraso usa o
/// primeiro valor válido de `is_valid_delay` na mesma ordem (valores inválidos são ignorados no
/// nível e o `0` final é o último recurso). O destino salvo só é herdado por `EntryPoint::Window`,
/// e o ponto de entrada nunca decide privacidade.
pub fn resolve_launch(
    cli: &LaunchOverrides,
    entry: &EntryDefaults,
    prefs: &AppConfig,
) -> LaunchSettings {
    LaunchSettings {
        origin: entry.origin,
        mode: cli.mode.or(entry.mode).unwrap_or(prefs.default_mode),
        delay_secs: first_valid_delay([
            cli.delay_secs,
            entry.delay_secs,
            Some(prefs.default_delay_secs),
        ]),
        timing: cli.timing.or(entry.timing).unwrap_or(prefs.timing),
        after: cli
            .after
            .or(entry.after)
            .or_else(|| saved_destination(entry, prefs)),
        private: cli.private.unwrap_or(prefs.private_mode),
    }
}

/// Escolhe o primeiro atraso válido entre os níveis da precedência.
/// Input: `candidates` na ordem CLI, ponto de entrada e preferências | Output: o primeiro valor
/// aceito por `is_valid_delay` ou `FALLBACK_DELAY_SECS` quando nenhum for aceito.
fn first_valid_delay(candidates: [Option<u8>; 3]) -> u8 {
    candidates
        .into_iter()
        .flatten()
        .find(|secs| is_valid_delay(*secs))
        .unwrap_or(FALLBACK_DELAY_SECS)
}

/// Aplica a regra de herança do destino salvo a partir do ponto de entrada.
/// Input: `entry` com a origem e o destino sugeridos e `prefs` com as preferências salvas |
/// Output: `Some` do destino salvo apenas para `EntryPoint::Window`; `None` para capturas rápidas.
fn saved_destination(entry: &EntryDefaults, prefs: &AppConfig) -> Option<AfterCapture> {
    match entry.origin {
        EntryPoint::Window => prefs.after_capture,
        EntryPoint::Quick => None,
    }
}

/// Gera o nome de arquivo sem extensão a partir de um padrão com tokens.
/// Input: `pattern` com tokens entre chaves e `stamp` com a data e hora já decompostas |
/// Output: `Ok` com o nome limpo e limitado, ou `Err(FileNameError)` para token desconhecido ou
/// nome vazio.
pub fn render_file_name(pattern: &str, stamp: &Stamp) -> Result<String, FileNameError> {
    let expanded = expand_tokens(pattern, stamp)?;
    let trimmed = sanitize_expanded(&expanded);
    if trimmed.is_empty() {
        Err(FileNameError::Empty)
    } else {
        Ok(trimmed)
    }
}

/// Gera o nome de arquivo completo, com a extensão do formato de imagem escolhido.
/// Input: `pattern`, `stamp` e `format` | Output: `Ok` com o nome e a extensão (ex.: `x.png`), ou
/// o mesmo erro de `render_file_name`.
///
/// O limite de `MAX_FILE_NAME_CHARS` vale só para a parte sem a extensão.
pub fn file_name_with_extension(
    pattern: &str,
    stamp: &Stamp,
    format: ImageFormat,
) -> Result<String, FileNameError> {
    let name = render_file_name(pattern, stamp)?;
    Ok(format!("{name}.{}", format.extension()))
}

/// Substitui os tokens conhecidos do padrão pelo texto correspondente do carimbo.
/// Input: `pattern` bruto e `stamp` | Output: `Ok` com o texto expandido ou
/// `Err(FileNameError::UnknownToken)` no primeiro token desconhecido.
///
/// Um `{` sem `}` posterior e um `}` fora de token são texto literal.
fn expand_tokens(pattern: &str, stamp: &Stamp) -> Result<String, FileNameError> {
    let mut expanded = String::new();
    let mut rest = pattern;
    while let Some(open) = rest.find('{') {
        expanded.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('}') {
            None => {
                expanded.push_str(&rest[open..]);
                rest = "";
                break;
            }
            Some(close) => {
                let name = &after[..close];
                match token_text(name, stamp) {
                    Some(text) => expanded.push_str(&text),
                    None => return Err(FileNameError::UnknownToken(name.to_string())),
                }
                rest = &after[close + 1..];
            }
        }
    }
    expanded.push_str(rest);
    Ok(expanded)
}

/// Converte o nome de um token conhecido no texto formatado do carimbo.
/// Input: `name` entre chaves (sensível a maiúsculas) e `stamp` | Output: `Some` com o texto do
/// token ou `None` quando o nome não é reconhecido.
fn token_text(name: &str, stamp: &Stamp) -> Option<String> {
    match name {
        "date" => Some(format!(
            "{:04}-{:02}-{:02}",
            stamp.year, stamp.month, stamp.day
        )),
        "time" => Some(format!(
            "{:02}-{:02}-{:02}",
            stamp.hour, stamp.minute, stamp.second
        )),
        "year" => Some(format!("{:04}", stamp.year)),
        "month" => Some(format!("{:02}", stamp.month)),
        "day" => Some(format!("{:02}", stamp.day)),
        "hour" => Some(format!("{:02}", stamp.hour)),
        "minute" => Some(format!("{:02}", stamp.minute)),
        "second" => Some(format!("{:02}", stamp.second)),
        _ => None,
    }
}

/// Troca caracteres problemáticos e limita o tamanho do texto já expandido.
/// Input: `expanded` com os tokens já substituídos | Output: nome sem separadores de caminho,
/// sem pontos/brancos no início e com no máximo `MAX_FILE_NAME_CHARS` caracteres.
///
/// A troca acontece antes de aparar, então um caractere de controle isolado vira `_` em vez de
/// desaparecer; pontos no meio ou no fim do nome são preservados.
fn sanitize_expanded(expanded: &str) -> String {
    let mut replaced = String::with_capacity(expanded.len());
    for ch in expanded.chars() {
        replaced.push(match ch {
            '/' | '\\' | ':' => '_',
            other if other.is_control() => '_',
            other => other,
        });
    }
    let trimmed = replaced
        .trim_start_matches(|c: char| c == '.' || c.is_whitespace())
        .trim_end();
    let limited: String = trimmed.chars().take(MAX_FILE_NAME_CHARS).collect();
    limited.trim_end().to_string()
}

/// Escolhe um caminho de arquivo que ainda não existe no diretório informado.
/// Input: `dir`, `file_name` desejado e `exists`, um predicado que informa se um caminho já existe |
/// Output: `PathBuf` livre, com contador ` (n)` quando houver colisão.
///
/// `exists` precisa acabar devolvendo `false`: o contador cresce sem limite superior. Não há acesso
/// a disco aqui; quem chama passa, por exemplo, `|p| p.exists()`.
pub fn unique_path(dir: &Path, file_name: &str, exists: impl Fn(&Path) -> bool) -> PathBuf {
    let wanted = dir.join(file_name);
    if !exists(&wanted) {
        return wanted;
    }
    let (stem, extension) = split_stem_extension(file_name);
    let mut counter = 2u32;
    loop {
        let candidate = dir.join(format!("{stem} ({counter}){extension}"));
        if !exists(&candidate) {
            return candidate;
        }
        counter += 1;
    }
}

/// Separa o nome de arquivo em base e extensão a partir do último ponto não inicial.
/// Input: `file_name` bruto | Output: tupla `(base, extensão)`, com extensão vazia quando o nome
/// não tem ponto ou só tem ponto inicial.
fn split_stem_extension(file_name: &str) -> (&str, &str) {
    match file_name.rfind('.') {
        Some(0) | None => (file_name, ""),
        Some(index) => file_name.split_at(index),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Carimbo fixo usado nos testes de nome de arquivo.
    /// Input: nenhum | Output: `Stamp` de 2026-03-07 09:05:02.
    fn stamp() -> Stamp {
        Stamp {
            year: 2026,
            month: 3,
            day: 7,
            hour: 9,
            minute: 5,
            second: 2,
        }
    }

    /// Renderiza um padrão com o carimbo fixo.
    /// Input: `pattern` | Output: resultado de `render_file_name`.
    fn render(pattern: &str) -> Result<String, FileNameError> {
        render_file_name(pattern, &stamp())
    }

    #[test]
    fn resolve_launch_falls_back_to_preferences() {
        let prefs = AppConfig {
            default_mode: CaptureMode::Window,
            default_delay_secs: 5,
            timing: TimingPreference::Frozen,
            after_capture: Some(AfterCapture::Copy),
            private_mode: true,
            ..AppConfig::default()
        };
        let resolved = resolve_launch(
            &LaunchOverrides::default(),
            &EntryDefaults::default(),
            &prefs,
        );
        assert_eq!(resolved.origin, EntryPoint::Window);
        assert_eq!(resolved.mode, CaptureMode::Window);
        assert_eq!(resolved.delay_secs, 5);
        assert_eq!(resolved.timing, TimingPreference::Frozen);
        assert_eq!(resolved.after, Some(AfterCapture::Copy));
        assert!(resolved.private);
    }

    #[test]
    fn invalid_delay_is_skipped_per_level() {
        let prefs = AppConfig {
            default_delay_secs: 9,
            ..AppConfig::default()
        };
        let entry = EntryDefaults {
            delay_secs: Some(4),
            ..EntryDefaults::default()
        };
        let cli = LaunchOverrides {
            delay_secs: Some(7),
            ..LaunchOverrides::default()
        };
        assert_eq!(
            resolve_launch(&cli, &entry, &prefs).delay_secs,
            FALLBACK_DELAY_SECS
        );
        let zero = LaunchOverrides {
            delay_secs: Some(0),
            ..LaunchOverrides::default()
        };
        assert_eq!(resolve_launch(&zero, &entry, &prefs).delay_secs, 0);
    }

    #[test]
    fn quick_entry_does_not_inherit_the_saved_destination() {
        let prefs = AppConfig {
            after_capture: Some(AfterCapture::Edit),
            ..AppConfig::default()
        };
        let quick = EntryDefaults {
            origin: EntryPoint::Quick,
            ..EntryDefaults::default()
        };
        assert_eq!(
            resolve_launch(&LaunchOverrides::default(), &quick, &prefs).after,
            None
        );
        let forced = LaunchOverrides {
            after: Some(AfterCapture::CopyEdit),
            ..LaunchOverrides::default()
        };
        assert_eq!(
            resolve_launch(&forced, &quick, &prefs).after,
            Some(AfterCapture::CopyEdit)
        );
    }

    #[test]
    fn unknown_tokens_report_the_inner_text() {
        assert_eq!(
            render("a{}b"),
            Err(FileNameError::UnknownToken(String::new()))
        );
        assert_eq!(
            render("{a{date}}"),
            Err(FileNameError::UnknownToken("a{date".to_string()))
        );
        assert_eq!(
            render("{ time}"),
            Err(FileNameError::UnknownToken(" time".to_string()))
        );
        assert_eq!(render("a{date").unwrap(), "a{date");
        assert_eq!(render("{date}}").unwrap(), "2026-03-07}");
    }

    #[test]
    fn separators_and_trimming_follow_the_spec() {
        assert_eq!(render("../../etc/passwd").unwrap(), "_.._etc_passwd");
        assert_eq!(render("\t").unwrap(), "_");
        assert_eq!(render(". . x").unwrap(), "x");
        assert_eq!(render("fim.").unwrap(), "fim.");
        assert_eq!(render("  "), Err(FileNameError::Empty));
    }

    #[test]
    fn long_names_are_cut_by_characters() {
        let accented = "é".repeat(130);
        assert_eq!(render(&accented).unwrap(), "é".repeat(120));
        assert_eq!(
            file_name_with_extension(&"c".repeat(200), &stamp(), ImageFormat::Jpeg).unwrap(),
            format!("{}.jpg", "c".repeat(120))
        );
    }

    #[test]
    fn unique_path_picks_the_first_free_number() {
        let taken = ["shot.png", "shot (3).png"];
        let resolved = unique_path(Path::new("/caps"), "shot.png", |p| {
            taken.contains(&p.file_name().and_then(|n| n.to_str()).unwrap_or_default())
        });
        assert_eq!(resolved, PathBuf::from("/caps/shot (2).png"));

        let plain = unique_path(Path::new("/caps"), "notes", |_| false);
        assert_eq!(plain, PathBuf::from("/caps/notes"));

        // Só o nome sem contador existe, então o primeiro número livre é 2.
        let hidden_taken = [".hidden"];
        let hidden = unique_path(Path::new("/caps"), ".hidden", |p| {
            hidden_taken.contains(&p.file_name().and_then(|n| n.to_str()).unwrap_or_default())
        });
        assert_eq!(hidden, PathBuf::from("/caps/.hidden (2)"));
    }
}
