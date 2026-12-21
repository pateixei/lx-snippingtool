//! Módulo: `i18n_tests`
//! Objetivos: Testes de aceite da tarefa 2D.1: catálogo central pt-BR/en sem chaves faltando nem
//! repetidas, marcadores `{0}` coerentes entre os idiomas, detecção do idioma por `LC_ALL`,
//! `LC_MESSAGES` e `LANG`, resolução da preferência e rótulos traduzidos que, em pt-BR, repetem
//! exatamente os textos antigos de `home` e `prefs_form`.
//! Principais itens: testes de `Language`, `LanguagePreference`, `LANGUAGE_CHOICES`, `Msg::ALL`,
//! `text`, `text_with`, `language_from_locale`, `detect_language`, dos rótulos `*_text` e de
//! `home::recent_items_in`.
//! Última alteração: 2026-12-21

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use lx_snip_core::config::{CaptureMode, ThemePreference, TimingPreference};
use lx_snip_core::delivery::AfterCapture;
use lx_snip_core::home::{age_label, mode_label, recent_items, recent_items_in, RecentItem};
use lx_snip_core::i18n::{
    after_text, age_text, delay_text, detect_language, file_name_error_text, language_from_locale,
    language_text, mode_text, text, text_with, theme_text, timing_text, Language,
    LanguagePreference, Msg, LANGUAGE_CHOICES,
};
use lx_snip_core::prefs_form::{
    after_label, delay_label, describe_file_name_error, theme_label, timing_label,
};
use lx_snip_core::settings::FileNameError;
use lx_snip_core::storage::SnipEntry;

/// Monta um leitor de ambiente falso a partir de pares nome/valor.
/// Input: `pairs` | Output: função que devolve o valor do nome, se houver.
fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let map: HashMap<String, String> = pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    move |name: &str| map.get(name).cloned()
}

#[test]
fn language_codes() {
    assert_eq!(Language::PtBr.code(), "pt-BR");
    assert_eq!(Language::En.code(), "en");
}

#[test]
fn catalog_has_every_key_once_and_both_languages() {
    assert_eq!(Msg::ALL.len(), 66);
    let unique: HashSet<Msg> = Msg::ALL.iter().copied().collect();
    assert_eq!(unique.len(), Msg::ALL.len(), "Msg::ALL tem chave repetida");
    for msg in Msg::ALL {
        let pt = text(Language::PtBr, msg);
        let en = text(Language::En, msg);
        assert!(!pt.trim().is_empty(), "{msg:?} sem texto pt-BR");
        assert!(!en.trim().is_empty(), "{msg:?} sem texto en");
        assert_eq!(
            pt.matches("{0}").count(),
            en.matches("{0}").count(),
            "{msg:?}: marcadores diferentes entre os idiomas"
        );
        let same_allowed = matches!(msg, Msg::LanguagePtBr | Msg::LanguageEn);
        if !same_allowed {
            assert_ne!(pt, en, "{msg:?} não foi traduzido");
        }
    }
}

#[test]
fn catalog_spot_checks() {
    assert_eq!(text(Language::PtBr, Msg::OpenFile), "Abrir arquivo");
    assert_eq!(text(Language::En, Msg::OpenFile), "Open file");
    assert_eq!(text(Language::PtBr, Msg::Settings), "Ajustes");
    assert_eq!(text(Language::En, Msg::Settings), "Settings");
    assert_eq!(text(Language::PtBr, Msg::Language), "Idioma");
    assert_eq!(text(Language::En, Msg::Language), "Language");
    assert_eq!(
        text(Language::PtBr, Msg::LanguagePtBr),
        "Português (Brasil)"
    );
    assert_eq!(text(Language::En, Msg::LanguageEn), "English");
    assert_eq!(
        text(Language::PtBr, Msg::TipPaste),
        "Colar a imagem da área de transferência (Ctrl+V)"
    );
    assert_eq!(
        text(Language::En, Msg::TipOpenFile),
        "Open a PNG or JPEG image (Ctrl+O)"
    );
    assert_eq!(
        text(Language::PtBr, Msg::UnsupportedFile),
        "Formato não suportado (use PNG ou JPEG)."
    );
}

#[test]
fn text_with_replaces_every_placeholder() {
    assert_eq!(
        text_with(Language::PtBr, Msg::SaveFailed, "disco cheio"),
        "Não foi possível salvar: disco cheio"
    );
    assert_eq!(text_with(Language::En, Msg::Quality, "85"), "Quality 85");
    assert_eq!(
        text_with(Language::En, Msg::FileNameExample, "Snip.png"),
        "Example: Snip.png"
    );
    // Sem marcador: sai igual.
    assert_eq!(text_with(Language::En, Msg::Save, "x"), "Save");
}

#[test]
fn locale_values_map_to_languages() {
    assert_eq!(language_from_locale("pt_BR.UTF-8"), Some(Language::PtBr));
    assert_eq!(language_from_locale("pt_PT"), Some(Language::PtBr));
    assert_eq!(language_from_locale("PT_br"), Some(Language::PtBr));
    assert_eq!(language_from_locale(" pt "), Some(Language::PtBr));
    assert_eq!(language_from_locale("en_US.UTF-8"), Some(Language::En));
    assert_eq!(language_from_locale("de_DE.UTF-8"), Some(Language::En));
    assert_eq!(language_from_locale("C"), Some(Language::En));
    assert_eq!(language_from_locale("POSIX"), Some(Language::En));
    assert_eq!(language_from_locale(""), None);
    assert_eq!(language_from_locale("   "), None);
}

#[test]
fn detection_follows_posix_precedence() {
    assert_eq!(detect_language(env(&[])), Language::En);
    assert_eq!(
        detect_language(env(&[("LANG", "pt_BR.UTF-8")])),
        Language::PtBr
    );
    assert_eq!(
        detect_language(env(&[
            ("LANG", "pt_BR.UTF-8"),
            ("LC_MESSAGES", "en_US.UTF-8")
        ])),
        Language::En
    );
    assert_eq!(
        detect_language(env(&[
            ("LANG", "en_US.UTF-8"),
            ("LC_MESSAGES", "en_US.UTF-8"),
            ("LC_ALL", "pt_BR.UTF-8"),
        ])),
        Language::PtBr
    );
    // Variável vazia não conta: passa para a próxima.
    assert_eq!(
        detect_language(env(&[("LC_ALL", ""), ("LANG", "pt_BR.UTF-8")])),
        Language::PtBr
    );
    // `LANGUAGE` e `LC_CTYPE` não são consultadas.
    assert_eq!(
        detect_language(env(&[
            ("LANGUAGE", "pt_BR:en"),
            ("LC_CTYPE", "pt_BR.UTF-8")
        ])),
        Language::En
    );
}

#[test]
fn preference_resolution() {
    assert_eq!(LanguagePreference::default(), LanguagePreference::Auto);
    assert_eq!(
        LANGUAGE_CHOICES,
        [
            LanguagePreference::Auto,
            LanguagePreference::PtBr,
            LanguagePreference::En
        ]
    );
    for system in [Language::PtBr, Language::En] {
        assert_eq!(LanguagePreference::Auto.resolve(system), system);
        assert_eq!(LanguagePreference::PtBr.resolve(system), Language::PtBr);
        assert_eq!(LanguagePreference::En.resolve(system), Language::En);
    }
}

#[test]
fn portuguese_labels_match_the_old_functions() {
    for mode in [
        CaptureMode::Rect,
        CaptureMode::Freeform,
        CaptureMode::Window,
        CaptureMode::Fullscreen,
        CaptureMode::Record,
    ] {
        assert_eq!(mode_text(Language::PtBr, mode), mode_label(mode));
    }
    for timing in [
        TimingPreference::Auto,
        TimingPreference::Frozen,
        TimingPreference::Live,
    ] {
        assert_eq!(timing_text(Language::PtBr, timing), timing_label(timing));
    }
    for after in [
        None,
        Some(AfterCapture::Edit),
        Some(AfterCapture::Copy),
        Some(AfterCapture::CopyEdit),
    ] {
        assert_eq!(after_text(Language::PtBr, after), after_label(after));
    }
    for theme in [
        ThemePreference::System,
        ThemePreference::Light,
        ThemePreference::Dark,
    ] {
        assert_eq!(theme_text(Language::PtBr, theme), theme_label(theme));
    }
    for secs in [0u8, 3, 5, 10] {
        assert_eq!(delay_text(Language::PtBr, secs), delay_label(secs));
    }
    for age in [
        0u64, 59, 60, 3_599, 3_600, 86_399, 86_400, 172_799, 172_800, 10_000_000,
    ] {
        assert_eq!(age_text(Language::PtBr, age), age_label(age));
    }
    for err in [
        FileNameError::Empty,
        FileNameError::UnknownToken("foo".to_string()),
    ] {
        assert_eq!(
            file_name_error_text(Language::PtBr, &err),
            describe_file_name_error(&err)
        );
    }
}

#[test]
fn english_labels() {
    assert_eq!(
        mode_text(Language::En, CaptureMode::Fullscreen),
        "Full screen"
    );
    assert_eq!(
        timing_text(Language::En, TimingPreference::Live),
        "Live (experimental)"
    );
    assert_eq!(after_text(Language::En, None), "Entry point default");
    assert_eq!(
        after_text(Language::En, Some(AfterCapture::CopyEdit)),
        "Copy and open in the editor"
    );
    assert_eq!(theme_text(Language::En, ThemePreference::Dark), "Dark");
    assert_eq!(
        language_text(Language::En, LanguagePreference::Auto),
        "Automatic (system)"
    );
    assert_eq!(
        language_text(Language::PtBr, LanguagePreference::Auto),
        "Automático (do sistema)"
    );
    assert_eq!(delay_text(Language::En, 0), "No delay");
    assert_eq!(delay_text(Language::En, 5), "5 seconds");
    assert_eq!(age_text(Language::En, 30), "just now");
    assert_eq!(age_text(Language::En, 120), "2 min ago");
    assert_eq!(age_text(Language::En, 7_200), "2 h ago");
    assert_eq!(age_text(Language::En, 86_400), "1 day ago");
    assert_eq!(age_text(Language::En, 3 * 86_400), "3 days ago");
    assert_eq!(
        file_name_error_text(Language::En, &FileNameError::UnknownToken("foo".into())),
        "Unknown placeholder: {foo}. Use {date}, {time}, {year}, {month}, {day}, {hour}, {minute} or {second}."
    );
    assert_eq!(
        file_name_error_text(Language::En, &FileNameError::Empty),
        "The file name is empty."
    );
}

/// Cria uma entrada de histórico com a idade indicada em relação a `now`.
/// Input: `name`, `now` e `age_secs` | Output: `SnipEntry`.
fn entry(name: &str, now: SystemTime, age_secs: u64) -> SnipEntry {
    SnipEntry {
        path: PathBuf::from(format!("/snips/{name}")),
        created_at: now - Duration::from_secs(age_secs),
        byte_size: 10,
    }
}

#[test]
fn recent_items_are_labelled_in_the_language() {
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    let entries = vec![
        entry("old.png", now, 2 * 86_400),
        entry("new.png", now, 30),
        entry("mid.png", now, 7_200),
    ];
    let en = recent_items_in(Language::En, &entries, now, 2);
    assert_eq!(
        en,
        vec![
            RecentItem {
                path: PathBuf::from("/snips/new.png"),
                label: "just now".to_string(),
            },
            RecentItem {
                path: PathBuf::from("/snips/mid.png"),
                label: "2 h ago".to_string(),
            },
        ]
    );
    assert_eq!(
        recent_items_in(Language::PtBr, &entries, now, 8),
        recent_items(&entries, now, 8)
    );
    let future = vec![entry("f.png", now - Duration::from_secs(10), 0)];
    assert_eq!(
        recent_items_in(Language::En, &future, now - Duration::from_secs(20), 8)[0].label,
        "just now"
    );
}
