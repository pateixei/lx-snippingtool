//! Módulo: `shortcuts_tests`
//! Objetivos: Testes de aceite da tarefa 2D.8: escolha da forma de registro pelo desktop,
//! leitura e escrita de listas e strings GVariant, normalização de combinações, e instalação e
//! remoção do atalho do GNOME contra um `gsettings` em memória: sem sobrescrever comando
//! personalizado, sem roubar combinação já usada, preservando os atalhos alheios e voltando ao
//! estado anterior ao desfazer.
//! Principais itens: testes de `shortcut_backend`, `manual_instructions`, `parse_strv`,
//! `format_strv`, `parse_string`, `format_string`, `normalize_binding`, `shortcut_command`,
//! `install_gnome_shortcut` e `uninstall_gnome_shortcut`.
//! Última alteração: 2026-12-21

use std::collections::HashMap;

use lx_snip_core::shortcuts::{
    format_string, format_strv, install_gnome_shortcut, manual_instructions, normalize_binding,
    parse_string, parse_strv, shortcut_backend, shortcut_command, uninstall_gnome_shortcut,
    GSettings, ShortcutBackend, ShortcutError, ShortcutOutcome, CUSTOM_LIST_KEY, CUSTOM_SCHEMA,
    DEFAULT_BINDING, MEDIA_KEYS_SCHEMA, SHORTCUT_ARGS, SHORTCUT_NAME, SHORTCUT_PATH,
};

/// Caminho de um atalho personalizado alheio.
const OTHER: &str = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/custom0/";

/// `gsettings` em memória: chaves ausentes falham na leitura, como esquemas inexistentes.
/// Armazena: `values` e `writes` (cada `set`/`reset` em ordem) | Principais métodos: os de
/// `GSettings`.
#[derive(Default)]
struct FakeSettings {
    /// Valores por (esquema, chave), em texto GVariant.
    values: HashMap<(String, String), String>,
    /// Registro das escritas: `"set <esquema> <chave> <valor>"` ou `"reset <esquema> <chave>"`.
    writes: Vec<String>,
    /// Quando presente, todo `set` falha com esta mensagem.
    fail_set: Option<String>,
}

impl FakeSettings {
    /// Define um valor inicial.
    /// Input: `schema`, `key` e `value` | Output: `self` para encadear.
    fn with(mut self, schema: &str, key: &str, value: &str) -> Self {
        self.values
            .insert((schema.to_string(), key.to_string()), value.to_string());
        self
    }

    /// Define um atalho personalizado completo.
    /// Input: `path`, `name`, `command` e `binding` | Output: `self` para encadear.
    fn with_custom(self, path: &str, name: &str, command: &str, binding: &str) -> Self {
        let schema = format!("{CUSTOM_SCHEMA}:{path}");
        self.with(&schema, "name", &format_string(name))
            .with(&schema, "command", &format_string(command))
            .with(&schema, "binding", &format_string(binding))
    }

    /// Lê um valor atual.
    /// Input: `schema` e `key` | Output: o valor ou `None`.
    fn value(&self, schema: &str, key: &str) -> Option<String> {
        self.values
            .get(&(schema.to_string(), key.to_string()))
            .cloned()
    }

    /// Lista atual de atalhos personalizados.
    /// Input: nenhum | Output: os caminhos.
    fn list(&self) -> Vec<String> {
        parse_strv(
            &self
                .value(MEDIA_KEYS_SCHEMA, CUSTOM_LIST_KEY)
                .unwrap_or_default(),
        )
        .unwrap_or_default()
    }
}

impl GSettings for FakeSettings {
    /// Lê uma chave; ausente vira erro.
    /// Input: `schema` e `key` | Output: valor ou erro.
    fn get(&mut self, schema: &str, key: &str) -> Result<String, String> {
        self.value(schema, key)
            .ok_or_else(|| format!("No such key {schema} {key}"))
    }

    /// Grava uma chave e registra a escrita.
    /// Input: `schema`, `key` e `value` | Output: `Ok(())` ou o erro configurado.
    fn set(&mut self, schema: &str, key: &str, value: &str) -> Result<(), String> {
        if let Some(err) = &self.fail_set {
            return Err(err.clone());
        }
        self.writes.push(format!("set {schema} {key} {value}"));
        self.values
            .insert((schema.to_string(), key.to_string()), value.to_string());
        Ok(())
    }

    /// Apaga uma chave e registra a escrita.
    /// Input: `schema` e `key` | Output: `Ok(())`.
    fn reset(&mut self, schema: &str, key: &str) -> Result<(), String> {
        self.writes.push(format!("reset {schema} {key}"));
        self.values.remove(&(schema.to_string(), key.to_string()));
        Ok(())
    }
}

/// Esquema realocável do atalho deste app.
/// Input: nenhum | Output: `"<CUSTOM_SCHEMA>:<SHORTCUT_PATH>"`.
fn ours() -> String {
    format!("{CUSTOM_SCHEMA}:{SHORTCUT_PATH}")
}

#[test]
fn constants_keep_the_phase_one_shortcut() {
    assert_eq!(
        SHORTCUT_PATH,
        "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/lx-snippingtool/"
    );
    assert_eq!(DEFAULT_BINDING, "<Control><Shift>s");
    assert_eq!(SHORTCUT_NAME, "LX Snipping Tool");
    assert_eq!(SHORTCUT_ARGS, ["--mode", "rect"]);
}

#[test]
fn backend_from_current_desktop() {
    assert_eq!(shortcut_backend(Some("GNOME")), ShortcutBackend::Gnome);
    assert_eq!(
        shortcut_backend(Some("ubuntu:GNOME")),
        ShortcutBackend::Gnome
    );
    assert_eq!(shortcut_backend(Some("gnome")), ShortcutBackend::Gnome);
    assert_eq!(shortcut_backend(Some("KDE")), ShortcutBackend::Kde);
    assert_eq!(shortcut_backend(Some("sway")), ShortcutBackend::Manual);
    assert_eq!(
        shortcut_backend(Some("GNOME-Flashback:Unity")),
        ShortcutBackend::Manual
    );
    assert_eq!(shortcut_backend(Some("")), ShortcutBackend::Manual);
    assert_eq!(shortcut_backend(None), ShortcutBackend::Manual);
}

#[test]
fn instructions_mention_the_command_and_keys() {
    for backend in [
        ShortcutBackend::Kde,
        ShortcutBackend::Gnome,
        ShortcutBackend::Manual,
    ] {
        let text = manual_instructions(backend, "/x/lx --mode rect");
        assert!(text.contains("/x/lx --mode rect"), "{text}");
        assert!(text.contains("Ctrl+Shift+S"), "{text}");
    }
    assert!(manual_instructions(ShortcutBackend::Kde, "c").contains("System Settings"));
}

#[test]
fn gvariant_string_lists() {
    assert_eq!(parse_strv("@as []"), Some(vec![]));
    assert_eq!(parse_strv("[]"), Some(vec![]));
    assert_eq!(parse_strv("  ['a']\n"), Some(vec!["a".to_string()]));
    assert_eq!(
        parse_strv("['/a/', \"/b/\",'c']"),
        Some(vec!["/a/".to_string(), "/b/".to_string(), "c".to_string()])
    );
    assert_eq!(parse_strv(r"['it\'s']"), Some(vec!["it's".to_string()]));
    for bad in [
        "",
        "['a'",
        "['a',]",
        "['a' 'b']",
        "[a]",
        "nothing",
        "['a'] x",
    ] {
        assert_eq!(parse_strv(bad), None, "{bad:?}");
    }
    assert_eq!(format_strv(&[]), "@as []");
    let items = vec!["/a/".to_string(), "it's".to_string()];
    assert_eq!(format_strv(&items), r"['/a/', 'it\'s']");
    assert_eq!(parse_strv(&format_strv(&items)), Some(items));
}

#[test]
fn gvariant_strings() {
    assert_eq!(format_string("a b"), "'a b'");
    assert_eq!(format_string(r"it's \o/"), r"'it\'s \\o/'");
    assert_eq!(
        parse_string("'<Control><Shift>s'"),
        Some("<Control><Shift>s".into())
    );
    assert_eq!(parse_string(" \"x\" \n"), Some("x".into()));
    assert_eq!(
        parse_string(&format_string(r"it's \o/")),
        Some(r"it's \o/".into())
    );
    assert_eq!(parse_string("x"), None);
    assert_eq!(parse_string("'x' y"), None);
    assert_eq!(parse_string("'x"), None);
}

#[test]
fn bindings_are_normalized() {
    let want = Some("<Control><Shift>s".to_string());
    assert_eq!(normalize_binding("<Control><Shift>s"), want);
    assert_eq!(normalize_binding("<Shift><Control>S"), want);
    assert_eq!(normalize_binding("<Primary><shift>s"), want);
    assert_eq!(normalize_binding(" <Ctrl><Shift>s "), want);
    assert_eq!(
        normalize_binding("<Super><Alt>Print"),
        Some("<Alt><Super>print".to_string())
    );
    assert_eq!(normalize_binding("Print"), Some("print".to_string()));
    assert_eq!(normalize_binding(""), None);
    assert_eq!(normalize_binding("disabled"), None);
    assert_eq!(normalize_binding("<Control>"), None);
    assert_eq!(normalize_binding("<Hyper>s"), None);
    assert_ne!(normalize_binding("<Shift><Super>s"), want);
}

#[test]
fn command_quotes_paths_with_spaces() {
    assert_eq!(shortcut_command("/x/lx"), "/x/lx --mode rect");
    assert_eq!(shortcut_command("/my apps/lx"), "'/my apps/lx' --mode rect");
}

#[test]
fn fresh_install_then_uninstall_restores_the_list() {
    let mut gs = FakeSettings::default()
        .with(MEDIA_KEYS_SCHEMA, CUSTOM_LIST_KEY, &format!("['{OTHER}']"))
        .with_custom(
            OTHER,
            "Task manager",
            "/usr/bin/tm",
            "<Shift><Control>Escape",
        );
    let out = install_gnome_shortcut(&mut gs, "/x/lx --mode rect").unwrap();
    assert_eq!(
        out,
        ShortcutOutcome::Installed {
            command: "/x/lx --mode rect".into()
        }
    );
    assert_eq!(
        gs.list(),
        vec![OTHER.to_string(), SHORTCUT_PATH.to_string()]
    );
    assert_eq!(gs.value(&ours(), "name"), Some("'LX Snipping Tool'".into()));
    assert_eq!(
        gs.value(&ours(), "command"),
        Some("'/x/lx --mode rect'".into())
    );
    assert_eq!(
        gs.value(&ours(), "binding"),
        Some("'<Control><Shift>s'".into())
    );
    // A lista é gravada por último.
    match gs.writes.last() {
        Some(last) => {
            assert!(last.starts_with(&format!("set {MEDIA_KEYS_SCHEMA} {CUSTOM_LIST_KEY}")))
        }
        None => panic!("nada foi gravado"),
    }

    let out = uninstall_gnome_shortcut(&mut gs).unwrap();
    assert_eq!(
        out,
        ShortcutOutcome::Removed {
            command: "/x/lx --mode rect".into()
        }
    );
    assert_eq!(gs.list(), vec![OTHER.to_string()]);
    assert_eq!(gs.value(&ours(), "command"), None);
    assert_eq!(gs.value(&ours(), "binding"), None);
    assert_eq!(gs.value(&ours(), "name"), None);
    // O atalho alheio continua intacto.
    assert_eq!(
        gs.value(&format!("{CUSTOM_SCHEMA}:{OTHER}"), "command"),
        Some("'/usr/bin/tm'".into())
    );
}

#[test]
fn install_into_an_empty_list_and_remove_back_to_empty() {
    let mut gs = FakeSettings::default().with(MEDIA_KEYS_SCHEMA, CUSTOM_LIST_KEY, "@as []");
    install_gnome_shortcut(&mut gs, "/x/lx --mode rect").unwrap();
    assert_eq!(gs.list(), vec![SHORTCUT_PATH.to_string()]);
    uninstall_gnome_shortcut(&mut gs).unwrap();
    assert_eq!(
        gs.value(MEDIA_KEYS_SCHEMA, CUSTOM_LIST_KEY),
        Some("@as []".into())
    );
}

#[test]
fn same_command_is_already_installed() {
    let mut gs = FakeSettings::default()
        .with(
            MEDIA_KEYS_SCHEMA,
            CUSTOM_LIST_KEY,
            &format!("['{SHORTCUT_PATH}']"),
        )
        .with_custom(
            SHORTCUT_PATH,
            SHORTCUT_NAME,
            "/x/lx --mode rect",
            DEFAULT_BINDING,
        );
    let out = install_gnome_shortcut(&mut gs, "/x/lx --mode rect").unwrap();
    assert_eq!(
        out,
        ShortcutOutcome::AlreadyInstalled {
            command: "/x/lx --mode rect".into()
        }
    );
    assert!(gs.writes.is_empty());
}

#[test]
fn customized_command_is_never_overwritten() {
    let custom = "/home/u/.local/bin/lx-snippingtool --mode rect --timing live --quick";
    let mut gs = FakeSettings::default()
        .with(
            MEDIA_KEYS_SCHEMA,
            CUSTOM_LIST_KEY,
            &format!("['{SHORTCUT_PATH}', '{OTHER}']"),
        )
        .with_custom(SHORTCUT_PATH, SHORTCUT_NAME, custom, DEFAULT_BINDING);
    let out = install_gnome_shortcut(&mut gs, "/x/lx --mode rect").unwrap();
    assert_eq!(
        out,
        ShortcutOutcome::KeptUserCommand {
            command: custom.into()
        }
    );
    assert!(gs.writes.is_empty());

    // Desfazer remove a entrada e informa o comando que havia.
    let out = uninstall_gnome_shortcut(&mut gs).unwrap();
    assert_eq!(
        out,
        ShortcutOutcome::Removed {
            command: custom.into()
        }
    );
    assert_eq!(gs.list(), vec![OTHER.to_string()]);
}

#[test]
fn binding_used_by_another_custom_shortcut_is_a_conflict() {
    let mut gs = FakeSettings::default()
        .with(MEDIA_KEYS_SCHEMA, CUSTOM_LIST_KEY, &format!("['{OTHER}']"))
        .with_custom(OTHER, "Flameshot", "flameshot gui", "<Shift><Control>S");
    let out = install_gnome_shortcut(&mut gs, "/x/lx --mode rect").unwrap();
    assert_eq!(
        out,
        ShortcutOutcome::Conflict {
            owner: "Flameshot".into()
        }
    );
    assert!(gs.writes.is_empty());
}

#[test]
fn unnamed_conflict_reports_the_path() {
    let schema = format!("{CUSTOM_SCHEMA}:{OTHER}");
    let mut gs = FakeSettings::default()
        .with(MEDIA_KEYS_SCHEMA, CUSTOM_LIST_KEY, &format!("['{OTHER}']"))
        .with(&schema, "binding", "'<Control><Shift>s'");
    let out = install_gnome_shortcut(&mut gs, "/x/lx --mode rect").unwrap();
    assert_eq!(
        out,
        ShortcutOutcome::Conflict {
            owner: OTHER.into()
        }
    );
}

#[test]
fn binding_used_by_gnome_shell_is_a_conflict() {
    let mut gs = FakeSettings::default()
        .with(MEDIA_KEYS_SCHEMA, CUSTOM_LIST_KEY, "@as []")
        .with(
            "org.gnome.shell.keybindings",
            "show-screenshot-ui",
            "['Print', '<Ctrl><Shift>s']",
        );
    let out = install_gnome_shortcut(&mut gs, "/x/lx --mode rect").unwrap();
    assert_eq!(
        out,
        ShortcutOutcome::Conflict {
            owner: "org.gnome.shell.keybindings show-screenshot-ui".into()
        }
    );
    assert!(gs.writes.is_empty());
}

#[test]
fn unrelated_bindings_do_not_conflict() {
    let mut gs = FakeSettings::default()
        .with(MEDIA_KEYS_SCHEMA, CUSTOM_LIST_KEY, &format!("['{OTHER}']"))
        .with_custom(
            OTHER,
            "Task manager",
            "/usr/bin/tm",
            "<Shift><Control>Escape",
        )
        .with(
            "org.gnome.shell.keybindings",
            "show-screenshot-ui",
            "['Print']",
        )
        .with(
            "org.gnome.shell.keybindings",
            "screenshot",
            "['<Shift>Print']",
        );
    assert!(matches!(
        install_gnome_shortcut(&mut gs, "/x/lx --mode rect").unwrap(),
        ShortcutOutcome::Installed { .. }
    ));
}

#[test]
fn uninstall_without_our_entry_writes_nothing() {
    let mut gs =
        FakeSettings::default().with(MEDIA_KEYS_SCHEMA, CUSTOM_LIST_KEY, &format!("['{OTHER}']"));
    assert_eq!(
        uninstall_gnome_shortcut(&mut gs).unwrap(),
        ShortcutOutcome::NotInstalled
    );
    assert!(gs.writes.is_empty());
}

#[test]
fn errors_are_reported() {
    let mut missing = FakeSettings::default();
    assert!(matches!(
        install_gnome_shortcut(&mut missing, "c"),
        Err(ShortcutError::GSettings(_))
    ));
    let mut garbage = FakeSettings::default().with(MEDIA_KEYS_SCHEMA, CUSTOM_LIST_KEY, "oops");
    assert_eq!(
        install_gnome_shortcut(&mut garbage, "c"),
        Err(ShortcutError::Unparsable("oops".into()))
    );
    assert_eq!(
        uninstall_gnome_shortcut(&mut garbage),
        Err(ShortcutError::Unparsable("oops".into()))
    );
    let mut readonly = FakeSettings {
        fail_set: Some("read-only".into()),
        ..FakeSettings::default()
    }
    .with(MEDIA_KEYS_SCHEMA, CUSTOM_LIST_KEY, "@as []");
    assert_eq!(
        install_gnome_shortcut(&mut readonly, "c"),
        Err(ShortcutError::GSettings("read-only".into()))
    );
    assert_eq!(
        readonly.list(),
        Vec::<String>::new(),
        "a lista não pode mudar"
    );
}
