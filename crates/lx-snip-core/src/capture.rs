//! Módulo: `capture`
//! Objetivos: Definir os contratos puros de captura do `lx-snippingtool`: temporização ao vivo
//! congelada com consentimento, seleção em pixels da fonte, confirmação da retirada das superfícies do overlay
//! e triagem de quadros por geração/sequência. Sem I/O, relógio ou threads.
//! Principais itens: `AttemptId`, `CaptureTiming`, `EffectiveTiming`, `FallbackReason`,
//! `LiveSupport`, `TimingDecision`, `Selection`, `SurfaceSet`, `FrameStamp`,
//! `RetirementReceipt`, `FrameDecision` e `CaptureFailure`.
//! Última alteração: 2026-12-19

use std::collections::BTreeSet;

use thiserror::Error;

use crate::geometry::{GeometryError, PixelRegion, ViewportTransform};
use crate::scene::{Point, Rect};

/// Identificador opaco de uma tentativa de captura.
/// Armazena: `0` (campo posicional do número da tentativa) |
/// Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AttemptId(pub u64);

/// Modo de temporização pedido pelo chamador antes de abrir a captura.
/// Armazena: variantes `Auto`, `Live` e `Frozen` | Principais métodos: `decide`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureTiming {
    /// Usa a captura ao vivo quando ela for suportada e já validada; senão congela.
    Auto,
    /// Exige captura ao vivo; se a fonte não for suportada, cai para congelado pedindo consentimento.
    Live,
    /// Usa quadros congelados por padrão, sem pedir consentimento.
    Frozen,
}

/// Temporização efetivamente aplicada após considerar o suporte da fonte.
/// Armazena: variantes `Live` e `Frozen` | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectiveTiming {
    /// Captura ao vivo de frames novos da fonte.
    Live,
    /// Captura de uma imagem congelada da fonte.
    Frozen,
}

/// Motivo pelo qual um pedido não pôde ser atendido com captura ao vivo.
/// Armazena: variantes `Unsupported` e `NotValidated` | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FallbackReason {
    /// A fonte de vídeo não é suportada pelo backend.
    Unsupported,
    /// A fonte é suportada, mas ainda não foi validada em execução real.
    NotValidated,
}

/// Capability reportada pelo backend para uma fonte de vídeo.
/// Armazena: `supported` e `validated` | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiveSupport {
    /// Indica se o backend consegue ler frames ao vivo desta fonte.
    pub supported: bool,
    /// Indica se a leitura ao vivo desta fonte já foi validada antes de ser liberada.
    pub validated: bool,
}

/// Decisão de temporização acompanhada do motivo do fallback e da necessidade de consentimento.
/// Armazena: `effective`, `reason` (`Option<FallbackReason>`) e `needs_consent` |
/// Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimingDecision {
    /// Temporização que será aplicada.
    pub effective: EffectiveTiming,
    /// Motivo do fallback para congelado, quando houve fallback.
    pub reason: Option<FallbackReason>,
    /// Indica que o congelado exige consentimento explícito do usuário.
    pub needs_consent: bool,
}

impl CaptureTiming {
    /// Resolve o modo pedido contra o suporte reportado da fonte.
    /// Input: `support` (`LiveSupport`) |
    /// Output: `TimingDecision` com a temporização efetiva, motivo e consentimento.
    pub fn decide(self, support: LiveSupport) -> TimingDecision {
        match self {
            Self::Frozen => TimingDecision {
                effective: EffectiveTiming::Frozen,
                reason: None,
                needs_consent: false,
            },
            Self::Auto => {
                if support.supported && support.validated {
                    TimingDecision {
                        effective: EffectiveTiming::Live,
                        reason: None,
                        needs_consent: false,
                    }
                } else {
                    let reason = if support.supported {
                        FallbackReason::NotValidated
                    } else {
                        FallbackReason::Unsupported
                    };
                    TimingDecision {
                        effective: EffectiveTiming::Frozen,
                        reason: Some(reason),
                        needs_consent: false,
                    }
                }
            }
            Self::Live => {
                if support.supported {
                    TimingDecision {
                        effective: EffectiveTiming::Live,
                        reason: None,
                        needs_consent: false,
                    }
                } else {
                    TimingDecision {
                        effective: EffectiveTiming::Frozen,
                        reason: Some(FallbackReason::Unsupported),
                        needs_consent: true,
                    }
                }
            }
        }
    }
}

/// Seleção feita pelo usuário que precisa virar uma região em pixels da fonte.
/// Armazena: variantes `Rect`, `Lasso`, `Window` e `Full` | Principais métodos: `to_pixel_region`.
#[derive(Debug, Clone, PartialEq)]
pub enum Selection {
    /// Retângulo em coordenadas locais do overlay.
    Rect(Rect),
    /// Traçado de laço livre em coordenadas locais do overlay.
    Lasso(Vec<Point>),
    /// Janela identificada pelo backend, a quem pertencem os limites.
    Window(u64),
    /// Fonte inteira, sem polígono.
    Full,
}

impl Selection {
    /// Converte a seleção em uma região de pixels usando a transformação do viewport.
    /// Input: `transform` (`&ViewportTransform`) |
    /// Output: `Ok(Some(PixelRegion))`, `Ok(None)` para `Window` (limites do backend) ou
    /// `Err(GeometryError)` para seleção inválida.
    pub fn to_pixel_region(
        &self,
        transform: &ViewportTransform,
    ) -> Result<Option<PixelRegion>, GeometryError> {
        match self {
            Self::Rect(rect) => transform.map_rect(*rect).map(Some),
            Self::Lasso(points) => transform.map_path(points).map(Some),
            Self::Window(_) => Ok(None),
            Self::Full => Ok(Some(transform.full_region())),
        }
    }
}

/// Superfícies do overlay cuja retirada da tela precisa ser confirmada uma a uma.
/// Armazena: `pending` (`BTreeSet<u64>` de ids ainda sem confirmação) |
/// Principais métodos: `new`, `ack`, `pending` e `is_retired`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceSet {
    /// Ids de superfície aguardando a primeira confirmação.
    pending: BTreeSet<u64>,
}

impl SurfaceSet {
    /// Cria um conjunto a partir dos ids esperados, descartando repetições.
    /// Input: `ids` (`impl IntoIterator<Item = u64>`) | Output: `Self` com os ids distintos pendentes.
    pub fn new(ids: impl IntoIterator<Item = u64>) -> Self {
        Self {
            pending: ids.into_iter().collect(),
        }
    }

    /// Confirma a aposentadoria de uma superfície.
    /// Input: `id` (id da superfície) |
    /// Output: `true` apenas na primeira confirmação de um id esperado.
    pub fn ack(&mut self, id: u64) -> bool {
        self.pending.remove(&id)
    }

    /// Conta as superfícies que ainda aguardam confirmação.
    /// Input: nenhum | Output: número de ids pendentes (`usize`).
    pub fn pending(&self) -> usize {
        self.pending.len()
    }

    /// Verifica se todas as superfícies esperadas foram confirmadas.
    /// Input: nenhum | Output: `true` quando não há nenhum id pendente.
    pub fn is_retired(&self) -> bool {
        self.pending.is_empty()
    }
}

/// Carimbo de um frame observado pelo backend.
/// Armazena: `generation` e `sequence` | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameStamp {
    /// Geração da fonte atual; muda quando a fonte é recriada.
    pub generation: u64,
    /// Número de sequência monotônico dos frames dentro da geração.
    pub sequence: u64,
}

/// Recibo da retirada do overlay: geração da fonte, último quadro anterior e evidência do compositor.
/// Armazena: `generation`, `armed_sequence` e `presented` |
/// Principais métodos: `classify`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetirementReceipt {
    /// Geração de fonte para a qual o recibo vale.
    pub generation: u64,
    /// Sequência do último quadro visto antes da retirada do overlay.
    pub armed_sequence: u64,
    /// Indica se há evidência de que o compositor apresentou a tela já sem o overlay.
    pub presented: bool,
}

/// Classificação de um frame em relação a um recibo de aposentadoria.
/// Armazena: variantes `Stale`, `Eligible` e `Uncertain` | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameDecision {
    /// Frame de geração antiga ou anterior ao recibo; não serve.
    Stale,
    /// Quadro posterior à retirada comprovada; pode ser usado.
    Eligible,
    /// Quadro posterior ao recibo, mas sem evidência de que a tela estava sem o overlay.
    Uncertain,
}

impl RetirementReceipt {
    /// Classifica um frame observado contra este recibo.
    /// Input: `stamp` (`FrameStamp`) |
    /// Output: `FrameDecision::Stale` para geração divergente ou `sequence <= armed_sequence`,
    /// `Uncertain` sem apresentação e `Eligible` no caso restante.
    pub fn classify(&self, stamp: FrameStamp) -> FrameDecision {
        if stamp.generation != self.generation || stamp.sequence <= self.armed_sequence {
            return FrameDecision::Stale;
        }
        if !self.presented {
            return FrameDecision::Uncertain;
        }
        FrameDecision::Eligible
    }
}

/// Enumera as falhas possíveis de uma tentativa de captura.
/// Armazena: variantes `Cancelled`, `Denied`, `Unsupported`, `SourceChanged`, `StreamClosed`,
/// `UncertainFrame`, `TimedOut` e `Backend` | Principais métodos: `Display`, `Error`.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CaptureFailure {
    /// Usuário cancelou a captura antes da conclusão.
    #[error("capture cancelled")]
    Cancelled,
    /// Consentimento negado ou política rejeitou a captura.
    #[error("capture denied")]
    Denied,
    /// A fonte pedida não é suportada pelo backend.
    #[error("capture source unsupported")]
    Unsupported,
    /// A fonte mudou durante a captura, invalidando o recibo.
    #[error("capture source changed")]
    SourceChanged,
    /// O stream de frames foi fechado antes do resultado.
    #[error("capture stream closed")]
    StreamClosed,
    /// O frame final não pôde ser confirmado como apresentado.
    #[error("capture frame uncertain")]
    UncertainFrame,
    /// A captura excedeu o tempo esperado por um frame.
    #[error("capture timed out")]
    TimedOut,
    /// Falha reportada pelo backend com a mensagem original.
    #[error("capture backend failure: {0}")]
    Backend(String),
}
