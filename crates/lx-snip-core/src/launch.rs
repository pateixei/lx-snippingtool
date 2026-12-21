//! Módulo: `launch`
//! Objetivos: Traduzir, sem qualquer E/S nem dependência de `clap`, as flags da linha de comando já
//! convertidas em valores do núcleo na intenção de lançamento do app (tela inicial, histórico,
//! editor, captura ou abertura direta dos Ajustes (`--settings`), validando os conflitos de
//! `--home` e `--settings`, o atraso da captura e montando os argumentos da captura disparada pela
//! tela inicial e os argumentos do processo filho que abre os Ajustes em outro processo.
//! Principais itens: `LaunchArgs`, `LaunchIntent`, `LaunchPlan`, `LaunchError`, `CaptureCommand`,
//! `plan_launch`, `parse_delay_arg`, `mode_cli_name`, `capture_command_args` e
//! `settings_command_args`.
//! Última alteração: 2026-12-21

use std::path::PathBuf;

use thiserror::Error;

use crate::config::{is_valid_delay, CaptureMode, TimingPreference};
use crate::delivery::{AfterCapture, EntryPoint};
use crate::settings::{EntryDefaults, LaunchOverrides};

/// Reunir as flags da linha de comando já convertidas para os tipos do núcleo.
/// Armazena: `mode`, `delay_secs`, `timing`, `after`, `quick`, `private`, `home`, `history` e
/// `editor` e `settings` | Principais métodos: `Default::default` (nenhuma flag ativa).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LaunchArgs {
    /// Modo de captura pedido pela linha de comando.
    pub mode: Option<CaptureMode>,
    /// Atraso antes da captura, em segundos, pedido pela linha de comando.
    pub delay_secs: Option<u8>,
    /// Temporização pedida pela linha de comando.
    pub timing: Option<TimingPreference>,
    /// Destino após a captura pedido pela linha de comando.
    pub after: Option<AfterCapture>,
    /// Indica uma captura rápida a partir do atalho instalado.
    pub quick: bool,
    /// Indica o modo privado: nenhuma persistência local da captura.
    pub private: bool,
    /// Indica a abertura da tela inicial em vez de uma captura.
    pub home: bool,
    /// Indica a abertura do histórico local de capturas.
    pub history: bool,
    /// Indica o arquivo a abrir no editor (`"-"` representa a entrada padrão).
    pub editor: Option<PathBuf>,
    /// Indica a abertura direta dos Ajustes (tela inicial com o painel de preferências aberto).
    pub settings: bool,
}

/// Enumera a ação única que o app executa ao ser lançado.
/// Armazena: variantes `Home`, `Settings`, `History`, `Editor` e `Capture` |
/// Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchIntent {
    /// Abrir a tela inicial do aplicativo.
    Home,
    /// Abrir a tela inicial já com o painel de Ajustes aberto.
    Settings,
    /// Abrir o histórico local de capturas.
    History,
    /// Abrir o editor de anotações no arquivo indicado.
    Editor(PathBuf),
    /// Disparar uma captura com os pedidos explícitos e os padrões do ponto de entrada.
    Capture {
        /// Escolhas explícitas vindas da linha de comando.
        overrides: LaunchOverrides,
        /// Padrões aplicados pelo ponto de entrada que disparou a captura.
        entry: EntryDefaults,
    },
}

/// Plano de lançamento pronto para ser aplicado, com a intenção e a privacidade imposta.
/// Armazena: `intent` e `private_override` | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchPlan {
    /// Intenção de lançamento escolhida.
    pub intent: LaunchIntent,
    /// Modo privado imposto pela linha de comando; `None` deixa a preferência decidir.
    pub private_override: Option<bool>,
}

/// Enumera as falhas possíveis ao planejar um lançamento a partir das flags da linha de comando.
/// Armazena: variantes `HomeConflict`, `InvalidDelay` e `SettingsConflict` |
/// Principais métodos: `Display`, `Error`.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LaunchError {
    /// `--home` combinado com uma flag incompatível; guarda o nome da flag (ex.: "--mode").
    #[error("--home cannot be combined with {0}")]
    HomeConflict(&'static str),
    /// Atraso fora de 0, 3, 5 ou 10.
    #[error("invalid delay: {0} (use 0, 3, 5 or 10)")]
    InvalidDelay(u8),
    /// `--settings` sem `--home` combinado com uma flag incompatível; guarda o nome da flag.
    #[error("--settings cannot be combined with {0}")]
    SettingsConflict(&'static str),
}

/// Captura disparada pela tela inicial em outro processo, descrita só por dados.
/// Armazena: `mode`, `delay_secs` e `private` | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureCommand {
    /// Modo de captura a executar.
    pub mode: CaptureMode,
    /// Atraso antes da captura, em segundos.
    pub delay_secs: u8,
    /// Modo privado imposto à captura.
    pub private: bool,
}

/// Planeja o lançamento a partir das flags da linha de comando.
/// Input: `args` com as flags já convertidas | Output: `LaunchPlan` com a intenção escolhida e o
/// override de privacidade, ou `LaunchError` quando `--home`/`--settings` conflita ou o atraso é
/// inválido.
///
/// Regras aplicadas, em ordem:
/// 1. `private_override` é `Some(true)` com `--private` e `None` sem a flag, para qualquer intenção.
/// 2. Com `--home` e/ou `--settings`, o primeiro conflito encontrado (nesta ordem: `--editor`,
///    `--history`, `--mode`, `--quick`, `--after`, `--timing` e `--delay`) devolve `HomeConflict`
///    (se `--home` estiver presente) ou `SettingsConflict` (só `--settings`); sem conflito, a
///    intenção é `Settings` quando `--settings` está presente e `Home` caso contrário. `--private`
///    e `--tray` não conflitam.
/// 3. Com `--editor`, a intenção é `Editor`, vencendo o histórico e ignorando as flags de captura.
/// 4. Sem editor, com `--history` a intenção é `History` e o atraso não é validado.
/// 5. Caso contrário a intenção é `Capture`: o atraso precisa ser válido e o ponto de entrada
///    (`Quick` ou `Window`) não define modo, atraso, temporização nem destino.
pub fn plan_launch(args: &LaunchArgs) -> Result<LaunchPlan, LaunchError> {
    let private_override = if args.private { Some(true) } else { None };
    let intent = if args.home || args.settings {
        if let Some(flag) = home_conflict(args) {
            return Err(if args.home {
                LaunchError::HomeConflict(flag)
            } else {
                LaunchError::SettingsConflict(flag)
            });
        }
        if args.settings {
            LaunchIntent::Settings
        } else {
            LaunchIntent::Home
        }
    } else if let Some(editor) = &args.editor {
        LaunchIntent::Editor(editor.clone())
    } else if args.history {
        LaunchIntent::History
    } else {
        validate_capture_delay(args.delay_secs)?;
        LaunchIntent::Capture {
            overrides: LaunchOverrides {
                mode: args.mode,
                delay_secs: args.delay_secs,
                timing: args.timing,
                after: args.after,
                private: private_override,
            },
            entry: EntryDefaults {
                origin: if args.quick {
                    EntryPoint::Quick
                } else {
                    EntryPoint::Window
                },
                ..EntryDefaults::default()
            },
        }
    };
    Ok(LaunchPlan {
        intent,
        private_override,
    })
}

/// Validar o atraso pedido para uma captura.
/// Input: `delay_secs` com o atraso pedido pela linha de comando | Output: `Ok(())` quando o atraso
/// está ausente ou é aceito por `is_valid_delay`, ou `LaunchError::InvalidDelay` com o valor.
fn validate_capture_delay(delay_secs: Option<u8>) -> Result<(), LaunchError> {
    match delay_secs {
        Some(delay) if !is_valid_delay(delay) => Err(LaunchError::InvalidDelay(delay)),
        _ => Ok(()),
    }
}

/// Procurar a primeira flag incompatível com a tela inicial ou com os Ajustes.
/// Input: `args` com `home` ou `settings` ligado e as demais flags | Output: o nome da primeira
/// flag em conflito (`"--editor"`, `"--history"`, `"--mode"`, `"--quick"`, `"--after"`,
/// `"--timing"` ou `"--delay"`) ou `None` quando `--home`/`--settings` pode ser combinado com o
/// resto.
fn home_conflict(args: &LaunchArgs) -> Option<&'static str> {
    if args.editor.is_some() {
        Some("--editor")
    } else if args.history {
        Some("--history")
    } else if args.mode.is_some() {
        Some("--mode")
    } else if args.quick {
        Some("--quick")
    } else if args.after.is_some() {
        Some("--after")
    } else if args.timing.is_some() {
        Some("--timing")
    } else if args.delay_secs.is_some() {
        Some("--delay")
    } else {
        None
    }
}

/// Converter o texto de `--delay` em um atraso válido, para uso como `value_parser` do `clap`.
/// Input: `raw` com o texto do argumento, sem aparar espaços | Output: `Ok` com o atraso quando o
/// texto é um `u8` aceito por `is_valid_delay`, ou `Err` com a mensagem de uso em português.
pub fn parse_delay_arg(raw: &str) -> Result<u8, String> {
    let secs = raw.parse::<u8>().map_err(|_| invalid_delay_message(raw))?;
    if !is_valid_delay(secs) {
        return Err(invalid_delay_message(raw));
    }
    Ok(secs)
}

/// Montar a mensagem de atraso inválido exibida ao usuário.
/// Input: `raw` com o texto recebido | Output: mensagem apontando os atrasos aceitos.
fn invalid_delay_message(raw: &str) -> String {
    format!("atraso inválido '{raw}': use 0, 3, 5 ou 10")
}

/// Traduzir um modo de captura no nome aceito por `--mode` na linha de comando.
/// Input: `mode` | Output: `"rect"`, `"freeform"`, `"window"`, `"full"` (para `Fullscreen`) ou
/// `"record"`.
pub fn mode_cli_name(mode: CaptureMode) -> &'static str {
    match mode {
        CaptureMode::Rect => "rect",
        CaptureMode::Freeform => "freeform",
        CaptureMode::Window => "window",
        CaptureMode::Fullscreen => "full",
        CaptureMode::Record => "record",
    }
}

/// Montar os argumentos da linha de comando de uma captura disparada pela tela inicial.
/// Input: `cmd` com o modo, o atraso e a privacidade | Output: vetor de argumentos começando em
/// `--mode`, com `--delay` sempre presente nas capturas (inclusive `0`) e `--private` quando o
/// modo privado está ligado; nunca inclui `--quick`, `--timing` nem `--home`.
pub fn capture_command_args(cmd: &CaptureCommand) -> Vec<String> {
    let mut args = vec!["--mode".to_string(), mode_cli_name(cmd.mode).to_string()];
    if cmd.mode != CaptureMode::Record {
        args.push("--delay".to_string());
        args.push(cmd.delay_secs.to_string());
    }
    if cmd.private {
        args.push("--private".to_string());
    }
    args
}

/// Montar os argumentos do processo filho que abre os Ajustes a partir do editor.
/// Input: `private` com o modo privado efetivo do processo atual | Output: `["--home",
/// "--settings"]`, seguido de `"--private"` quando `private` é `true`; nunca inclui flags de
/// captura, editor ou histórico.
pub fn settings_command_args(private: bool) -> Vec<String> {
    let mut args = vec!["--home".to_string(), "--settings".to_string()];
    if private {
        args.push("--private".to_string());
    }
    args
}
