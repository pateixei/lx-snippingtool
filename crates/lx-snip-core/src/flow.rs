//! Módulo: `flow`
//! Objetivos: Coordinar, de forma pura (sem I/O, relógio ou threads), a sequência de uma captura:
//! preparo da fonte, autorização, contagem regressiva, escolha de temporização ou seleção na tela,
//! confirmação da retirada das superfícies do overlay, entrega do resultado e liberação dos recursos.
//! Principais itens: `CaptureRequest`, `Phase`, `CaptureEvent`, `CaptureEffect` e `CaptureCoordinator`.
//! Última alteração: 2026-12-19

use std::collections::BTreeSet;

use crate::capture::{AttemptId, CaptureFailure, EffectiveTiming, Selection};

/// Pedido de captura recebido antes de abrir qualquer recurso.
/// Armazena: `timing`, `delay_secs`, `needs_authorization` e `direct` | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureRequest {
    /// Temporização efetivamente aplicada após considerar o suporte da fonte.
    pub timing: EffectiveTiming,
    /// Atraso pedido antes de tirar o quadro, em segundos.
    pub delay_secs: u8,
    /// Indica se o pedido exige autorização explícita antes de ler a fonte.
    pub needs_authorization: bool,
    /// Indica captura da tela inteira, sem seletor.
    pub direct: bool,
}

/// Fase da tentativa em curso no coordenador de captura.
/// Armazena: variantes `Idle`, `Preparing`, `Authorizing`, `Countdown`, `Selecting`, `Retiring`,
/// `Acquiring` e `Delivering` | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    /// Nenhuma tentativa em curso.
    #[default]
    Idle,
    /// Fonte e autorização ainda sendo preparadas.
    Preparing,
    /// Aguardando o consentimento do usuário para ler a fonte.
    Authorizing,
    /// Contagem regressiva antes do quadro.
    Countdown,
    /// Seletor na tela aguardando confirmação da seleção.
    Selecting,
    /// Aguardando a confirmação de que as superfícies do overlay saíram da tela.
    Retiring,
    /// Aguardando um quadro da fonte.
    Acquiring,
    /// Resultado em trânsito para o destino final.
    Delivering,
}

/// Evento que pode ocorrer durante uma tentativa de captura.
/// Armazena: variantes `Start`, `HostReady`, `SourceReady`, `DelayElapsed`, `FrameReady`,
/// `Confirmed`, `DelayConfirmed`, `SurfaceRetired`, `Delivered`, `Failed` e `Cancel` |
/// Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, PartialEq)]
pub enum CaptureEvent {
    /// Início de uma captura com o pedido informado (só vale em `Idle`).
    Start(CaptureRequest),
    /// O backend da fonte ficou pronto.
    HostReady(AttemptId),
    /// A fonte foi liberada (autorização concluída ou dispensada).
    SourceReady(AttemptId),
    /// A contagem regressiva terminou.
    DelayElapsed(AttemptId),
    /// Um quadro está pronto para uso.
    FrameReady(AttemptId),
    /// Seleção confirmada junto com as superfícies a retirar.
    Confirmed {
        /// Tentativa que confirmou a seleção.
        attempt: AttemptId,
        /// Seleção escolhida pelo usuário.
        selection: Selection,
        /// Superfícies do overlay ainda pendentes de retirada.
        surfaces: Vec<u64>,
    },
    /// Nova temporização confirmada no seletor, descartando a seleção feita.
    DelayConfirmed {
        /// Tentativa que confirmou o atraso.
        attempt: AttemptId,
        /// Atraso confirmado, em segundos.
        delay_secs: u8,
        /// Superfícies do overlay ainda pendentes de retirada.
        surfaces: Vec<u64>,
    },
    /// Uma superfície do overlay foi confirmada como retirada da tela.
    SurfaceRetired {
        /// Tentativa à qual a superfície pertencia.
        attempt: AttemptId,
        /// Identificador da superfície retirada.
        id: u64,
    },
    /// O resultado da captura foi entregue ao destino final.
    Delivered(AttemptId),
    /// A tentativa falhou com o motivo informado.
    Failed {
        /// Tentativa que falhou.
        attempt: AttemptId,
        /// Motivo da falha.
        failure: CaptureFailure,
    },
    /// Cancelamento pedido pelo usuário.
    Cancel,
}

/// Efeito que o coordenador pede ao restante do sistema para executar.
/// Armazena: variantes `Prepare`, `Authorize`, `StartCountdown`, `Acquire`, `ShowOverlay`,
/// `RetireAll`, `Release`, `Deliver` e `ReportFailure` | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, PartialEq)]
pub enum CaptureEffect {
    /// Preparar a fonte antes de qualquer leitura.
    Prepare(AttemptId),
    /// Pedir autorização explícita para ler a fonte.
    Authorize(AttemptId),
    /// Iniciar a contagem regressiva antes do quadro.
    StartCountdown {
        /// Tentativa que inicia a contagem.
        attempt: AttemptId,
        /// Duração da contagem, em segundos.
        secs: u8,
    },
    /// Tirar um quadro da fonte.
    Acquire(AttemptId),
    /// Mostrar o seletor na tela.
    ShowOverlay(AttemptId),
    /// Pedir a retirada de todas as superfícies do overlay.
    RetireAll(AttemptId),
    /// Liberar superfícies, sessão, imagens e trava da tentativa.
    Release(AttemptId),
    /// Entregar a imagem final com a seleção usada.
    Deliver {
        /// Tentativa que entrega o resultado.
        attempt: AttemptId,
        /// Seleção que define o conteúdo entregue.
        selection: Selection,
    },
    /// Reportar a falha da tentativa ao chamador.
    ReportFailure {
        /// Tentativa que falhou.
        attempt: AttemptId,
        /// Motivo da falha.
        failure: CaptureFailure,
    },
}

/// Redutor puro da captura: transforma eventos em efeitos e guarda a tentativa em curso.
/// Armazena: `phase`, `request`, `attempt`, `selection`, `delay_secs`, `pending`, `restarting` e `issued` |
/// Principais métodos: `new`, `phase`, `attempt` e `reduce`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CaptureCoordinator {
    /// Fase atual da tentativa.
    phase: Phase,
    /// Pedido em curso, ausente quando ocioso.
    request: Option<CaptureRequest>,
    /// Tentativa em curso, ausente quando ocioso.
    attempt: Option<AttemptId>,
    /// Seleção confirmada, se já houver.
    selection: Option<Selection>,
    /// Atraso vigente para a próxima retirada do quadro.
    delay_secs: u8,
    /// Superfícies cuja retirada ainda não foi confirmada.
    pending: BTreeSet<u64>,
    /// Indica que a retirada em curso é reinício por um novo atraso.
    restarting: bool,
    /// Número da próxima tentativa a ser emitida.
    issued: u64,
}

impl CaptureCoordinator {
    /// Cria um coordenador ocioso, sem tentativa em curso.
    /// Input: nenhum | Output: `CaptureCoordinator` em `Idle`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Informa a fase atual da tentativa.
    /// Input: nenhum | Output: `Phase` atual.
    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// Informa a tentativa em curso.
    /// Input: nenhum | Output: `Some(AttemptId)` em tentativa ativa, `None` em `Idle`.
    pub fn attempt(&self) -> Option<AttemptId> {
        self.attempt
    }

    /// Aplica um evento e devolve os efeitos pedidos para a fase seguinte.
    /// Input: `event` (`CaptureEvent`) | Output: `Vec<CaptureEffect>` (vazio se o evento não vale).
    pub fn reduce(&mut self, event: CaptureEvent) -> Vec<CaptureEffect> {
        match event {
            CaptureEvent::Start(request) => self.start(request),
            CaptureEvent::HostReady(attempt) => self.host_ready(attempt),
            CaptureEvent::SourceReady(attempt) => self.on_source_ready(attempt),
            CaptureEvent::DelayElapsed(attempt) => self.on_delay_elapsed(attempt),
            CaptureEvent::FrameReady(attempt) => self.on_frame_ready(attempt),
            CaptureEvent::Confirmed {
                attempt,
                selection,
                surfaces,
            } => self.on_confirmed(attempt, selection, surfaces),
            CaptureEvent::DelayConfirmed {
                attempt,
                delay_secs,
                surfaces,
            } => self.on_delay_confirmed(attempt, delay_secs, surfaces),
            CaptureEvent::SurfaceRetired { attempt, id } => self.on_surface_retired(attempt, id),
            CaptureEvent::Delivered(attempt) => self.on_delivered(attempt),
            CaptureEvent::Failed { attempt, failure } => self.on_failed(attempt, failure),
            CaptureEvent::Cancel => self.cancel(),
        }
    }

    /// Verifica se o evento pertence à tentativa em curso.
    /// Input: `attempt` (`AttemptId`) | Output: `true` quando é a tentativa ativa.
    fn current(&self, attempt: AttemptId) -> bool {
        self.attempt == Some(attempt)
    }

    /// Informa se a temporização efetiva é a captura congelada.
    /// Input: nenhum | Output: `true` para `Frozen`.
    fn frozen(&self) -> bool {
        self.request
            .is_some_and(|request| request.timing == EffectiveTiming::Frozen)
    }

    /// Informa se o pedido dispensa o seletor por ser a tela inteira.
    /// Input: nenhum | Output: `true` para captura direta.
    fn direct(&self) -> bool {
        self.request.is_some_and(|request| request.direct)
    }

    /// Volta o coordenador ao estado ocioso, preservando a contagem de tentativas emitidas.
    /// Input: nenhum | Output: estado interno zerado em `Idle`.
    fn reset(&mut self) {
        self.phase = Phase::Idle;
        self.request = None;
        self.attempt = None;
        self.selection = None;
        self.delay_secs = 0;
        self.pending.clear();
        self.restarting = false;
    }

    /// Abre uma nova tentativa com o pedido informado.
    /// Input: `request` (`CaptureRequest`) | Output: `[Prepare]` em `Idle`, senão `[]`.
    fn start(&mut self, request: CaptureRequest) -> Vec<CaptureEffect> {
        if self.phase != Phase::Idle {
            return Vec::new();
        }
        self.issued += 1;
        self.attempt = Some(AttemptId(self.issued));
        self.request = Some(request);
        self.delay_secs = request.delay_secs;
        self.phase = Phase::Preparing;
        match self.attempt {
            Some(attempt) => vec![CaptureEffect::Prepare(attempt)],
            None => Vec::new(),
        }
    }

    /// Trata a fonte ficando pronta, pedindo autorização quando o pedido exigir.
    /// Input: `attempt` (`AttemptId`) | Output: `[Authorize]` ou os efeitos da fonte pronta.
    fn host_ready(&mut self, attempt: AttemptId) -> Vec<CaptureEffect> {
        if !self.current(attempt) || self.phase != Phase::Preparing {
            return Vec::new();
        }
        if self
            .request
            .is_some_and(|request| request.needs_authorization)
        {
            self.phase = Phase::Authorizing;
            return vec![CaptureEffect::Authorize(attempt)];
        }
        self.source_ready(attempt)
    }

    /// Trata a fonte liberada pelo backend após a autorização.
    /// Input: `attempt` (`AttemptId`) | Output: efeitos da fonte pronta.
    fn on_source_ready(&mut self, attempt: AttemptId) -> Vec<CaptureEffect> {
        if !self.current(attempt) || self.phase != Phase::Authorizing {
            return Vec::new();
        }
        self.source_ready(attempt)
    }

    /// Aplica a fonte pronta: atraso pendente leva à contagem, senão ao próximo passo.
    /// Input: `attempt` (`AttemptId`) | Output: `[StartCountdown]` ou efeitos do atraso concluído.
    fn source_ready(&mut self, attempt: AttemptId) -> Vec<CaptureEffect> {
        if self.delay_secs > 0 {
            self.phase = Phase::Countdown;
            return vec![CaptureEffect::StartCountdown {
                attempt,
                secs: self.delay_secs,
            }];
        }
        self.delay_done(attempt)
    }

    /// Trata o fim da contagem regressiva.
    /// Input: `attempt` (`AttemptId`) | Output: efeitos do atraso concluído.
    fn on_delay_elapsed(&mut self, attempt: AttemptId) -> Vec<CaptureEffect> {
        if !self.current(attempt) || self.phase != Phase::Countdown {
            return Vec::new();
        }
        self.delay_done(attempt)
    }

    /// Após o atraso, congela direto ou mostra o seletor quando a temporização é ao vivo.
    /// Input: `attempt` (`AttemptId`) | Output: `[Acquire]` ou `[ShowOverlay]`.
    fn delay_done(&mut self, attempt: AttemptId) -> Vec<CaptureEffect> {
        if self.frozen() || self.direct() {
            self.phase = Phase::Acquiring;
            return vec![CaptureEffect::Acquire(attempt)];
        }
        self.phase = Phase::Selecting;
        vec![CaptureEffect::ShowOverlay(attempt)]
    }

    /// Trata o quadro pronto: entrega quando já há imagem confirmada, senão abre o seletor.
    /// Input: `attempt` (`AttemptId`) | Output: efeitos de entrega ou `[ShowOverlay]`.
    fn on_frame_ready(&mut self, attempt: AttemptId) -> Vec<CaptureEffect> {
        if !self.current(attempt) || self.phase != Phase::Acquiring {
            return Vec::new();
        }
        if self.selection.is_some() || self.direct() {
            return self.delivering(attempt);
        }
        self.phase = Phase::Selecting;
        vec![CaptureEffect::ShowOverlay(attempt)]
    }

    /// Guarda a seleção confirmada e começa a retirada das superfícies.
    /// Input: `attempt` (`AttemptId`), `selection` (`Selection`), `surfaces` (`Vec<u64>`) |
    /// Output: `[RetireAll]` e, sem pendência, os efeitos seguintes.
    fn on_confirmed(
        &mut self,
        attempt: AttemptId,
        selection: Selection,
        surfaces: Vec<u64>,
    ) -> Vec<CaptureEffect> {
        if !self.current(attempt) || self.phase != Phase::Selecting {
            return Vec::new();
        }
        self.selection = Some(selection);
        self.retire(attempt, surfaces, false)
    }

    /// Guarda um novo atraso, descarta a seleção e reinicia a captura após a retirada.
    /// Input: `attempt` (`AttemptId`), `delay_secs` (`u8`), `surfaces` (`Vec<u64>`) |
    /// Output: `[RetireAll]` e, sem pendência, os efeitos seguintes.
    fn on_delay_confirmed(
        &mut self,
        attempt: AttemptId,
        delay_secs: u8,
        surfaces: Vec<u64>,
    ) -> Vec<CaptureEffect> {
        if !self.current(attempt) || self.phase != Phase::Selecting {
            return Vec::new();
        }
        self.selection = None;
        self.delay_secs = delay_secs;
        self.retire(attempt, surfaces, true)
    }

    /// Entra em `Retiring` com as superfícies pendentes e avança se já não houver nenhuma.
    /// Input: `attempt` (`AttemptId`), `surfaces` (`Vec<u64>`), `restarting` (`bool`) |
    /// Output: `[RetireAll]` seguido dos efeitos da retirada imediata.
    fn retire(
        &mut self,
        attempt: AttemptId,
        surfaces: Vec<u64>,
        restarting: bool,
    ) -> Vec<CaptureEffect> {
        self.phase = Phase::Retiring;
        self.restarting = restarting;
        self.pending = surfaces.into_iter().collect();
        let mut effects = vec![CaptureEffect::RetireAll(attempt)];
        if self.pending.is_empty() {
            effects.extend(self.all_retired(attempt));
        }
        effects
    }

    /// Confirma a retirada de uma superfície e avança quando todas saíram da tela.
    /// Input: `attempt` (`AttemptId`), `id` (`u64`) | Output: efeitos da retirada final ou `[]`.
    fn on_surface_retired(&mut self, attempt: AttemptId, id: u64) -> Vec<CaptureEffect> {
        if !self.current(attempt) || self.phase != Phase::Retiring {
            return Vec::new();
        }
        if !self.pending.remove(&id) {
            return Vec::new();
        }
        if self.pending.is_empty() {
            return self.all_retired(attempt);
        }
        Vec::new()
    }

    /// Decide o próximo passo quando não resta superfície pendente.
    /// Input: `attempt` (`AttemptId`) | Output: efeitos de entrega, de nova aquisição ou da fonte pronta.
    fn all_retired(&mut self, attempt: AttemptId) -> Vec<CaptureEffect> {
        if self.restarting {
            self.restarting = false;
            return self.source_ready(attempt);
        }
        if self.frozen() || self.direct() {
            return self.delivering(attempt);
        }
        self.phase = Phase::Acquiring;
        vec![CaptureEffect::Acquire(attempt)]
    }

    /// Libera os recursos da tentativa e entrega a imagem com a seleção definida.
    /// Input: `attempt` (`AttemptId`) | Output: `[Release, Deliver]` em `Delivering`.
    fn delivering(&mut self, attempt: AttemptId) -> Vec<CaptureEffect> {
        let selection = match self.selection.take() {
            Some(selection) => selection,
            None => Selection::Full,
        };
        self.phase = Phase::Delivering;
        vec![
            CaptureEffect::Release(attempt),
            CaptureEffect::Deliver { attempt, selection },
        ]
    }

    /// Encerra a tentativa em curso sem efeitos, pois os recursos já foram liberados.
    /// Input: `attempt` (`AttemptId`) | Output: `[]` e estado `Idle`.
    fn on_delivered(&mut self, attempt: AttemptId) -> Vec<CaptureEffect> {
        if !self.current(attempt) || self.phase != Phase::Delivering {
            return Vec::new();
        }
        self.reset();
        Vec::new()
    }

    /// Trata o cancelamento liberando os recursos ainda em uso.
    /// Input: nenhum | Output: `[Release]` fora de `Delivering` e `[]` em `Idle` ou `Delivering`.
    fn cancel(&mut self) -> Vec<CaptureEffect> {
        if self.phase == Phase::Idle {
            return Vec::new();
        }
        let effects = if self.phase == Phase::Delivering {
            Vec::new()
        } else {
            match self.attempt {
                Some(attempt) => vec![CaptureEffect::Release(attempt)],
                None => Vec::new(),
            }
        };
        self.reset();
        effects
    }

    /// Trata a falha da tentativa em curso reportando o motivo.
    /// Input: `attempt` (`AttemptId`), `failure` (`CaptureFailure`) |
    /// Output: `[Release, ReportFailure]`, ou só `[ReportFailure]` durante a entrega.
    fn on_failed(&mut self, attempt: AttemptId, failure: CaptureFailure) -> Vec<CaptureEffect> {
        if !self.current(attempt) || self.phase == Phase::Idle {
            return Vec::new();
        }
        let mut effects = if self.phase == Phase::Delivering {
            Vec::new()
        } else {
            vec![CaptureEffect::Release(attempt)]
        };
        effects.push(CaptureEffect::ReportFailure { attempt, failure });
        self.reset();
        effects
    }
}
