//! Módulo: `delivery_tests`
//! Objetivos: Testes de aceite da política de entrega da captura (entrega 1D).
//! Principais itens: testes de `resolve`.
//! Última alteração: 2026-12-19

use lx_snip_core::delivery::{resolve, AfterCapture, DeliveryPlan, DeliveryRequest, EntryPoint};

/// Monta o plano esperado.
/// Input: copiar, editar, notificar, histórico e salvar | Output: `DeliveryPlan`.
fn plan(copy: bool, edit: bool, notify: bool, history: bool, auto_save: bool) -> DeliveryPlan {
    DeliveryPlan {
        copy,
        edit,
        notify,
        history,
        auto_save,
    }
}

#[test]
fn window_entry_keeps_the_current_behaviour() {
    let base = DeliveryRequest::default();
    assert_eq!(resolve(base), plan(false, true, false, false, false));
    let copying = DeliveryRequest {
        auto_copy: true,
        notify: true,
        history: true,
        ..base
    };
    assert_eq!(resolve(copying), plan(true, true, false, true, false));
}

#[test]
fn quick_entry_copies_without_opening_the_editor() {
    let quick = DeliveryRequest {
        origin: EntryPoint::Quick,
        notify: true,
        ..DeliveryRequest::default()
    };
    assert_eq!(resolve(quick), plan(true, false, true, false, false));
}

#[test]
fn explicit_choice_beats_entry_point_and_preferences() {
    let base = DeliveryRequest {
        origin: EntryPoint::Quick,
        auto_copy: true,
        notify: true,
        ..DeliveryRequest::default()
    };
    let with = |after| {
        resolve(DeliveryRequest {
            after: Some(after),
            ..base
        })
    };
    assert_eq!(
        with(AfterCapture::Edit),
        plan(false, true, false, false, false)
    );
    assert_eq!(
        with(AfterCapture::Copy),
        plan(true, false, true, false, false)
    );
    assert_eq!(
        with(AfterCapture::CopyEdit),
        plan(true, true, false, false, false)
    );
}

#[test]
fn private_mode_never_persists() {
    let request = DeliveryRequest {
        origin: EntryPoint::Quick,
        history: true,
        auto_save: true,
        private: true,
        ..DeliveryRequest::default()
    };
    assert_eq!(resolve(request), plan(true, false, false, false, false));
}
