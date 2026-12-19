//! Módulo: `capture_tests`
//! Objetivos: Testes de aceite dos contratos de captura (entrega 1A).
//! Principais itens: testes de `CaptureTiming`, `Selection`, `SurfaceSet` e `RetirementReceipt`.
//! Última alteração: 2026-12-19

use lx_snip_core::capture::{
    CaptureTiming, EffectiveTiming, FallbackReason, FrameDecision, FrameStamp, LiveSupport,
    RetirementReceipt, Selection, SurfaceSet, TimingDecision,
};
use lx_snip_core::geometry::{GeometryError, PixelSize, Rotation, ViewportTransform};
use lx_snip_core::scene::{Point, Rect};

/// Monta a decisão esperada.
/// Input: modo efetivo, motivo e consentimento | Output: `TimingDecision`.
fn decision(
    effective: EffectiveTiming,
    reason: Option<FallbackReason>,
    needs_consent: bool,
) -> TimingDecision {
    TimingDecision {
        effective,
        reason,
        needs_consent,
    }
}

#[test]
fn timing_never_goes_live_silently_or_without_support() {
    use CaptureTiming::{Auto, Frozen, Live};
    use EffectiveTiming as E;
    let none = LiveSupport {
        supported: false,
        validated: false,
    };
    let untested = LiveSupport {
        supported: true,
        validated: false,
    };
    let proven = LiveSupport {
        supported: true,
        validated: true,
    };
    let unsupported = Some(FallbackReason::Unsupported);
    assert_eq!(Frozen.decide(proven), decision(E::Frozen, None, false));
    assert_eq!(Auto.decide(proven), decision(E::Live, None, false));
    assert_eq!(
        Auto.decide(untested),
        decision(E::Frozen, Some(FallbackReason::NotValidated), false)
    );
    assert_eq!(Auto.decide(none), decision(E::Frozen, unsupported, false));
    assert_eq!(Live.decide(untested), decision(E::Live, None, false));
    assert_eq!(Live.decide(none), decision(E::Frozen, unsupported, true));
}

#[test]
fn selection_maps_to_source_pixels() {
    let size = PixelSize {
        width: 200,
        height: 100,
    };
    let t = ViewportTransform::new(Rect::new(0.0, 10.0, 50.0, 100.0), size)
        .unwrap()
        .with_rotation(Rotation::Cw90);
    let full = Selection::Full.to_pixel_region(&t).unwrap().unwrap();
    assert_eq!(
        (full.x, full.y, full.width, full.height, full.polygon),
        (0, 0, 200, 100, None)
    );
    assert_eq!(Selection::Window(5).to_pixel_region(&t), Ok(None));
    assert_eq!(
        Selection::Rect(Rect::new(0.0, 10.0, 50.0, 100.0)).to_pixel_region(&t),
        Ok(Some(t.full_region()))
    );
    let lasso = vec![Point::new(0.0, 10.0), Point::new(50.0, 110.0)];
    assert_eq!(
        Selection::Lasso(lasso).to_pixel_region(&t),
        Err(GeometryError::DegeneratePath)
    );
}

#[test]
fn surfaces_retire_only_after_every_expected_ack() {
    let mut set = SurfaceSet::new([1, 2, 2]);
    assert_eq!(set.pending(), 2);
    assert!(!set.ack(9));
    assert!(set.ack(1));
    assert!(!set.ack(1));
    assert!(!set.is_retired());
    assert!(set.ack(2));
    assert!(set.is_retired());
}

#[test]
fn frames_need_new_sequence_same_generation_and_presentation() {
    let receipt = RetirementReceipt {
        generation: 3,
        armed_sequence: 10,
        presented: true,
    };
    let stamp = |generation, sequence| FrameStamp {
        generation,
        sequence,
    };
    assert_eq!(receipt.classify(stamp(2, 11)), FrameDecision::Stale);
    assert_eq!(receipt.classify(stamp(3, 10)), FrameDecision::Stale);
    assert_eq!(receipt.classify(stamp(3, 11)), FrameDecision::Eligible);
    let blind = RetirementReceipt {
        presented: false,
        ..receipt
    };
    assert_eq!(blind.classify(stamp(3, 11)), FrameDecision::Uncertain);
    assert_eq!(blind.classify(stamp(3, 9)), FrameDecision::Stale);
}
