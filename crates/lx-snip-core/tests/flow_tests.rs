//! Módulo: `flow_tests`
//! Objetivos: Testes de aceite do coordenador de captura (entrega 1A).
//! Principais itens: testes de `CaptureCoordinator`.
//! Última alteração: 2026-12-19

use lx_snip_core::capture::{AttemptId, CaptureFailure, EffectiveTiming, Selection};
use lx_snip_core::flow::{
    CaptureCoordinator, CaptureEffect as Fx, CaptureEvent as Ev, CaptureRequest, Phase,
};
use lx_snip_core::scene::Rect;

const A: AttemptId = AttemptId(1);

/// Monta um pedido de captura.
/// Input: modo, atraso, autorização e captura direta | Output: `CaptureRequest`.
fn request(
    timing: EffectiveTiming,
    delay_secs: u8,
    needs_authorization: bool,
    direct: bool,
) -> CaptureRequest {
    CaptureRequest {
        timing,
        delay_secs,
        needs_authorization,
        direct,
    }
}

/// Leva um coordenador novo até o seletor, sem atraso nem autorização.
/// Input: modo | Output: coordenador em `Selecting`.
fn selecting(timing: EffectiveTiming) -> CaptureCoordinator {
    let mut c = CaptureCoordinator::new();
    c.reduce(Ev::Start(request(timing, 0, false, false)));
    c.reduce(Ev::HostReady(A));
    if timing == EffectiveTiming::Frozen {
        c.reduce(Ev::FrameReady(A));
    }
    assert_eq!(c.phase(), Phase::Selecting);
    c
}

/// Seleção retangular usada nos testes.
/// Input: nenhum | Output: `Selection`.
fn rect() -> Selection {
    Selection::Rect(Rect::new(1.0, 2.0, 3.0, 4.0))
}

/// Confirma a seleção com as superfícies indicadas.
/// Input: ids das superfícies | Output: evento `Confirmed`.
fn confirmed(surfaces: &[u64]) -> Ev {
    Ev::Confirmed {
        attempt: A,
        selection: rect(),
        surfaces: surfaces.to_vec(),
    }
}

/// Confirma a retirada de uma superfície.
/// Input: id | Output: evento `SurfaceRetired`.
fn retired(id: u64) -> Ev {
    Ev::SurfaceRetired { attempt: A, id }
}

#[test]
fn live_acquires_only_after_every_surface_is_gone() {
    let mut c = selecting(EffectiveTiming::Live);
    assert_eq!(c.reduce(confirmed(&[7, 8])), [Fx::RetireAll(A)]);
    assert!(c.reduce(confirmed(&[7])).is_empty());
    assert!(c.reduce(Ev::FrameReady(A)).is_empty());
    assert!(c.reduce(retired(7)).is_empty());
    assert!(c.reduce(retired(7)).is_empty());
    assert_eq!(c.reduce(retired(8)), [Fx::Acquire(A)]);
    assert_eq!(
        c.reduce(Ev::FrameReady(A)),
        [
            Fx::Release(A),
            Fx::Deliver {
                attempt: A,
                selection: rect()
            }
        ]
    );
    assert_eq!(c.phase(), Phase::Delivering);
    assert!(c.reduce(Ev::Delivered(A)).is_empty());
    assert_eq!((c.phase(), c.attempt()), (Phase::Idle, None));
}

#[test]
fn frozen_reuses_the_frame_taken_before_the_selector() {
    let mut c = selecting(EffectiveTiming::Frozen);
    c.reduce(confirmed(&[7]));
    assert_eq!(
        c.reduce(retired(7)),
        [
            Fx::Release(A),
            Fx::Deliver {
                attempt: A,
                selection: rect()
            }
        ]
    );
}

#[test]
fn no_surfaces_advances_immediately() {
    let mut c = selecting(EffectiveTiming::Live);
    assert_eq!(c.reduce(confirmed(&[])), [Fx::RetireAll(A), Fx::Acquire(A)]);
}

#[test]
fn authorization_comes_before_the_countdown_and_full_skips_the_selector() {
    let mut c = CaptureCoordinator::new();
    let start = Ev::Start(request(EffectiveTiming::Live, 3, true, true));
    assert_eq!(c.reduce(start.clone()), [Fx::Prepare(A)]);
    assert!(c.reduce(start).is_empty());
    assert_eq!(c.reduce(Ev::HostReady(A)), [Fx::Authorize(A)]);
    assert_eq!(
        c.reduce(Ev::SourceReady(A)),
        [Fx::StartCountdown {
            attempt: A,
            secs: 3
        }]
    );
    assert_eq!(c.reduce(Ev::DelayElapsed(A)), [Fx::Acquire(A)]);
    assert_eq!(
        c.reduce(Ev::FrameReady(A)),
        [
            Fx::Release(A),
            Fx::Deliver {
                attempt: A,
                selection: Selection::Full
            }
        ]
    );
}

#[test]
fn delay_chosen_in_the_selector_retires_it_and_takes_a_new_frame() {
    let mut c = selecting(EffectiveTiming::Frozen);
    let delay = Ev::DelayConfirmed {
        attempt: A,
        delay_secs: 5,
        surfaces: vec![1],
    };
    assert_eq!(c.reduce(delay), [Fx::RetireAll(A)]);
    assert_eq!(
        c.reduce(retired(1)),
        [Fx::StartCountdown {
            attempt: A,
            secs: 5
        }]
    );
    assert_eq!(c.reduce(Ev::DelayElapsed(A)), [Fx::Acquire(A)]);
    assert_eq!(c.reduce(Ev::FrameReady(A)), [Fx::ShowOverlay(A)]);
}

#[test]
fn cancel_and_failure_release_once_and_ignore_late_events() {
    let mut c = selecting(EffectiveTiming::Live);
    assert_eq!(c.reduce(Ev::Cancel), [Fx::Release(A)]);
    assert!(c.reduce(Ev::Cancel).is_empty());
    assert!(c.reduce(confirmed(&[])).is_empty());

    let b = AttemptId(2);
    let start = Ev::Start(request(EffectiveTiming::Live, 0, false, false));
    assert_eq!(c.reduce(start), [Fx::Prepare(b)]);
    let late = Ev::Failed {
        attempt: A,
        failure: CaptureFailure::TimedOut,
    };
    assert!(c.reduce(late).is_empty());
    assert!(c.reduce(Ev::HostReady(A)).is_empty());
    let failed = Ev::Failed {
        attempt: b,
        failure: CaptureFailure::Denied,
    };
    assert_eq!(
        c.reduce(failed),
        [
            Fx::Release(b),
            Fx::ReportFailure {
                attempt: b,
                failure: CaptureFailure::Denied
            }
        ]
    );
    assert_eq!(c.phase(), Phase::Idle);
}

#[test]
fn cancel_during_delivery_releases_nothing_again() {
    let mut c = selecting(EffectiveTiming::Frozen);
    c.reduce(confirmed(&[]));
    assert!(c.reduce(Ev::Cancel).is_empty());
    assert_eq!(c.phase(), Phase::Idle);
}
