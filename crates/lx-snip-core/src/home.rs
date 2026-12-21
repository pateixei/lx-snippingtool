//! Módulo: `home`
//! Objetivos: Manter, como lógica pura e sem E/S, o estado da tela inicial do `lx-snippingtool`:
//! o modo de captura e o atraso escolhidos pelo usuário, o modo privado efetivo (da linha de
//! comando ou das preferências), a lista de capturas recentes exibida e as intenções emitidas por
//! cada botão, além de ordenar e rotular as entradas do histórico mais recentes.
//! Principais itens: `MAX_RECENTS`, `HOME_MODES`, `RecentItem`, `age_label`, `recent_items`,
//! `recent_items_in`, `mode_label`, `HomeMessage`, `HomeIntent` e `HomeState`.
//! Última alteração: 2026-12-21

use std::cmp::Reverse;
use std::path::PathBuf;
use std::time::SystemTime;

use crate::config::{is_valid_delay, AppConfig, CaptureMode};
use crate::i18n::{age_text, Language};
use crate::launch::CaptureCommand;
use crate::storage::SnipEntry;

/// Número máximo de capturas recentes exibidas na tela inicial.
pub const MAX_RECENTS: usize = 8;

/// Modos de recorte oferecidos pelos botões da tela inicial (sem `Record`, que tem botão próprio).
pub const HOME_MODES: [CaptureMode; 4] = [
    CaptureMode::Rect,
    CaptureMode::Freeform,
    CaptureMode::Window,
    CaptureMode::Fullscreen,
];

/// Representa uma captura recente já rotulada com a idade legível para exibição.
/// Armazena: `path` do arquivo e `label` com a idade | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentItem {
    /// Caminho completo do arquivo da captura.
    pub path: PathBuf,
    /// Rótulo de idade em português para exibição na tela inicial.
    pub label: String,
}

/// Converte uma idade em segundos para o rótulo de tempo em português.
/// Input: `age_secs` idade da captura | Output: texto como "agora há pouco", "há N min",
/// "há N h", "há 1 dia" ou "há N dias".
pub fn age_label(age_secs: u64) -> String {
    if age_secs < 60 {
        "agora há pouco".to_string()
    } else if age_secs < 3_600 {
        format!("há {} min", age_secs / 60)
    } else if age_secs < 86_400 {
        format!("há {} h", age_secs / 3_600)
    } else {
        let days = age_secs / 86_400;
        if days == 1 {
            "há 1 dia".to_string()
        } else {
            format!("há {days} dias")
        }
    }
}

/// Seleciona capturas recentes traduzidas no idioma escolhido e rotula suas idades.
/// Input: `lang` idioma, `entries` do histórico, `now` instante de referência e `max` limite de itens |
/// Output: `Vec<RecentItem>` ordenado da mais nova para a mais antiga, com rótulo de `age_text`.
///
/// A ordenação é estável: empates em `created_at` mantêm a ordem de entrada. Datas no futuro
/// tenham idade zero.
pub fn recent_items_in(
    lang: Language,
    entries: &[SnipEntry],
    now: SystemTime,
    max: usize,
) -> Vec<RecentItem> {
    let mut ordered: Vec<&SnipEntry> = entries.iter().collect();
    ordered.sort_by_key(|entry| Reverse(entry.created_at));
    ordered
        .into_iter()
        .take(max)
        .map(|entry| {
            let age_secs = now
                .duration_since(entry.created_at)
                .map(|age| age.as_secs())
                .unwrap_or(0);
            RecentItem {
                path: entry.path.clone(),
                label: age_text(lang, age_secs),
            }
        })
        .collect()
}

/// Seleciona as capturas mais recentes, da mais nova para a mais antiga, e rotula suas idades.
/// Input: `entries` do histórico, `now` instante de referência e `max` limite de itens |
/// Output: `Vec<RecentItem>` ordenado (ordenação estável: empates mantêm a ordem de entrada).
///
/// A ordenação é estável: empates em `created_at` mantêm a ordem de entrada.
/// Datas no futuro rendem o rótulo "agora há pouco".
/// Equivale a `recent_items_in(Language::PtBr, entries, now, max)`.
pub fn recent_items(entries: &[SnipEntry], now: SystemTime, max: usize) -> Vec<RecentItem> {
    recent_items_in(Language::PtBr, entries, now, max)
}

/// Traduz um modo de captura para o rótulo exibido na interface.
/// Input: `mode` escolhido | Output: rótulo estático em português.
pub fn mode_label(mode: CaptureMode) -> &'static str {
    match mode {
        CaptureMode::Rect => "Retângulo",
        CaptureMode::Freeform => "Forma livre",
        CaptureMode::Window => "Janela",
        CaptureMode::Fullscreen => "Tela inteira",
        CaptureMode::Record => "Gravar tela",
    }
}

/// Enumera as mensagens da interface da tela inicial tratadas pelo estado.
/// Armazena: variantes `SelectMode`, `SelectDelay`, `New`, `Record`, `OpenFile`, `Paste`,
/// `OpenRecent`, `OpenHistory` e `OpenSettings` | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HomeMessage {
    /// Botão de modo de recorte selecionado.
    SelectMode(CaptureMode),
    /// Botão de atraso selecionado, em segundos.
    SelectDelay(u8),
    /// Botão "Novo" acionado.
    New,
    /// Botão de gravar a tela acionado.
    Record,
    /// Botão de abrir arquivo acionado.
    OpenFile,
    /// Botão de colar acionado.
    Paste,
    /// Item da lista de recentes acionado.
    OpenRecent(PathBuf),
    /// Botão de histórico acionado.
    OpenHistory,
    /// Botão de ajustes acionado.
    OpenSettings,
}

/// Enumera as intenções que a tela inicial pede ao restante do aplicativo.
/// Armazena: variantes `StartCapture`, `PickFile`, `Paste`, `OpenEditor`, `OpenHistory` e
/// `OpenSettings` | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HomeIntent {
    /// Disparar uma captura em outro processo.
    StartCapture(CaptureCommand),
    /// Abrir o seletor de arquivos.
    PickFile,
    /// Colar a área de transferência em uma nova captura.
    Paste,
    /// Abrir o arquivo no editor de anotações.
    OpenEditor(PathBuf),
    /// Abrir a janela do histórico local.
    OpenHistory,
    /// Abrir a janela de ajustes.
    OpenSettings,
}

/// Guarda o estado puro da tela inicial e decide qual intenção cada mensagem produz.
/// Armazena: `mode`, `delay_secs`, `private_override`, `private`, `recents` |
/// Principais métodos: `new`, `mode`, `delay_secs`, `is_private`, `recents`, `set_recents`,
/// `config_changed` e `update`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeState {
    /// Modo de recorte escolhido para as capturas.
    mode: CaptureMode,
    /// Atraso escolhido antes da captura, em segundos.
    delay_secs: u8,
    /// Valor de privacidade exigido pela linha de comando, quando houver.
    private_override: Option<bool>,
    /// Modo privado efetivo: do comando de linha ou das preferências.
    private: bool,
    /// Capturas recentes carregadas do histórico.
    recents: Vec<RecentItem>,
}

impl HomeState {
    /// Cria o estado inicial a partir das preferências e do override da linha de comando.
    /// Input: `config` com as preferências e `private_override` da CLI |
    /// Output: `HomeState` com `Record` convertido em `Rect`, atraso inválido zerado e sem
    /// recentes.
    pub fn new(config: &AppConfig, private_override: Option<bool>) -> Self {
        let mode = match config.default_mode {
            CaptureMode::Record => CaptureMode::Rect,
            other => other,
        };
        let delay_secs = if is_valid_delay(config.default_delay_secs) {
            config.default_delay_secs
        } else {
            0
        };
        let private = private_override.unwrap_or(config.private_mode);
        Self {
            mode,
            delay_secs,
            private_override,
            private,
            recents: Vec::new(),
        }
    }

    /// Devolve o modo de recorte escolhido.
    /// Input: nenhum | Output: `CaptureMode` atual.
    pub fn mode(&self) -> CaptureMode {
        self.mode
    }

    /// Devolve o atraso escolhido antes da captura.
    /// Input: nenhum | Output: atraso em segundos.
    pub fn delay_secs(&self) -> u8 {
        self.delay_secs
    }

    /// Indica se o modo privado está efetivo.
    /// Input: nenhum | Output: `true` no modo privado.
    pub fn is_private(&self) -> bool {
        self.private
    }

    /// Devolve as capturas recentes visíveis.
    /// Input: nenhum | Output: fatia vazia no modo privado ou as recentes guardadas.
    pub fn recents(&self) -> &[RecentItem] {
        if self.private {
            &[]
        } else {
            &self.recents
        }
    }

    /// Substitui a lista de capturas recentes guardada, mesmo no modo privado.
    /// Input: `items` recentes já rotuladas | Output: estado atualizado.
    pub fn set_recents(&mut self, items: Vec<RecentItem>) {
        self.recents = items;
    }

    /// Aplica novas preferências recalculando apenas o modo privado efetivo.
    /// Input: `config` atualizado | Output: estado com o novo `private`; modo e atraso escolhidos
    /// pelo usuário não mudam.
    pub fn config_changed(&mut self, config: &AppConfig) {
        self.private = self.private_override.unwrap_or(config.private_mode);
    }

    /// Aplica uma mensagem da interface e devolve a intenção pedida, se houver.
    /// Input: `msg` da interface | Output: `Some(HomeIntent)` para as ações ou `None` para as
    /// escolhas de modo e atraso.
    ///
    /// Regras:
    /// - `SelectMode(CaptureMode::Record)` é ignorado, pois a gravação tem botão próprio.
    /// - `SelectDelay` só aceita valores de `is_valid_delay`.
    /// - `New` e `Record` emitem `StartCapture`; gravar usa `Record` com atraso zero e não altera
    ///   o modo guardado.
    /// - `--private` é repassado ao processo filho apenas quando veio da linha de comando
    ///   (`private_override == Some(true)`); quando a privacidade vem da preferência, o processo
    ///   filho lê o próprio `config.toml`.
    /// - `OpenRecent` só emite `OpenEditor` fora do modo privado e para caminhos presentes em
    ///   `self.recents`.
    pub fn update(&mut self, msg: HomeMessage) -> Option<HomeIntent> {
        match msg {
            HomeMessage::SelectMode(CaptureMode::Record) => None,
            HomeMessage::SelectMode(mode) => {
                self.mode = mode;
                None
            }
            HomeMessage::SelectDelay(delay) => {
                if is_valid_delay(delay) {
                    self.delay_secs = delay;
                }
                None
            }
            HomeMessage::New => Some(HomeIntent::StartCapture(CaptureCommand {
                mode: self.mode,
                delay_secs: self.delay_secs,
                private: self.private_override == Some(true),
            })),
            HomeMessage::Record => Some(HomeIntent::StartCapture(CaptureCommand {
                mode: CaptureMode::Record,
                delay_secs: 0,
                private: self.private_override == Some(true),
            })),
            HomeMessage::OpenFile => Some(HomeIntent::PickFile),
            HomeMessage::Paste => Some(HomeIntent::Paste),
            HomeMessage::OpenRecent(path) => {
                let listed = !self.private && self.recents.iter().any(|item| item.path == path);
                listed.then_some(HomeIntent::OpenEditor(path))
            }
            HomeMessage::OpenHistory => Some(HomeIntent::OpenHistory),
            HomeMessage::OpenSettings => Some(HomeIntent::OpenSettings),
        }
    }
}
