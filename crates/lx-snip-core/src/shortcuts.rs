//! Módulo: `shortcuts`
//! Objetivos: Decidir, sem E/S direta, como registrar o atalho global por ambiente (GNOME por
//! `gsettings`, instruções para KDE e demais), detectar conflitos, nunca sobrescrever o comando
//! personalizado e permitir desfazer.
//! Principais itens: `ShortcutBackend`, `GSettings`, `ShortcutOutcome`, `ShortcutError`,
//! `shortcut_backend`, `manual_instructions`, `parse_strv`, `format_strv`, `parse_string`,
//! `format_string`, `normalize_binding`, `shortcut_command`, `install_gnome_shortcut` e
//! `uninstall_gnome_shortcut`.
//! Última alteração: 2026-12-21

/// Constantes GSettings, atalho padrão e teclas do GNOME Shell usadas no registro global.
/// Armazena: nenhum campo | Principais métodos: nenhum (constantes).
pub const MEDIA_KEYS_SCHEMA: &str = "org.gnome.settings-daemon.plugins.media-keys";

/// Chave da lista de atalhos personalizados do GNOME.
/// Armazena: nenhum campo | Principais métodos: nenhum (constante).
pub const CUSTOM_LIST_KEY: &str = "custom-keybindings";

/// Esquema base dos atalhos personalizados do GNOME.
/// Armazena: nenhum campo | Principais métodos: nenhum (constante).
pub const CUSTOM_SCHEMA: &str = "org.gnome.settings-daemon.plugins.media-keys.custom-keybinding";

/// Caminho do atalho personalizado pertencente a este aplikasi.
/// Armazena: nenhum campo | Principais métodos: nenhum (constante).
pub const SHORTCUT_PATH: &str =
    "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/lx-snippingtool/";

/// Nome exibido do atalho personalizado.
/// Armazena: nenhum campo | Principais métodos: nenhum (constante).
pub const SHORTCUT_NAME: &str = "LX Snipping Tool";

/// Combinação padrão do atalho global.
/// Armazena: nenhum campo | Principais métodos: nenhum (constante).
pub const DEFAULT_BINDING: &str = "<Control><Shift>s";

/// Argumentos fixos acrescentados ao executável no comando do atalho.
/// Armazena: nenhum campo | Principais métodos: nenhum (constante).
pub const SHORTCUT_ARGS: [&str; 2] = ["--mode", "rect"];

/// Atalhos do GNOME Shell conferidos contra conflito (esquema, chave).
/// Armazena: nenhum campo | Principais métodos: nenhum (constante).
pub const BUILTIN_BINDING_KEYS: [(&str, &str); 4] = [
    ("org.gnome.shell.keybindings", "show-screenshot-ui"),
    ("org.gnome.shell.keybindings", "screenshot"),
    ("org.gnome.shell.keybindings", "screenshot-window"),
    ("org.gnome.shell.keybindings", "show-screen-recording-ui"),
];

/// Identifica o ambiente responsável pelo registro manual ou automático do atalho.
/// Armazena: `Gnome`, `Kde` e `Manual` | Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutBackend {
    /// Registro automático pelo GNOME.
    Gnome,
    /// Instruções específicas para o KDE Plasma.
    Kde,
    /// Registro manual genérico para outros ambientes.
    Manual,
}

/// Lê e grava valores GVariant sem executar diretamente o programa `gsettings`.
/// Armazena: nenhum campo | Principais métodos: `get`, `set` e `reset`.
pub trait GSettings {
    /// Lê o texto GVariant de uma chave.
    /// Input: `schema` com o esquema e `key` com a chave | Output: valor em texto ou mensagem de
    /// erro.
    fn get(&mut self, schema: &str, key: &str) -> Result<String, String>;

    /// Grava o texto GVariant de uma chave.
    /// Input: `schema` com o esquema, `key` com a chave e `value` com o valor | Output: sucesso ou
    /// mensagem de erro.
    fn set(&mut self, schema: &str, key: &str, value: &str) -> Result<(), String>;

    /// Restaura uma chave ao valor padrão.
    /// Input: `schema` com o esquema e `key` com a chave | Output: sucesso ou mensagem de erro.
    fn reset(&mut self, schema: &str, key: &str) -> Result<(), String>;
}

/// Descreve o resultado de uma tentativa de instalação ou remoção do atalho.
/// Armazena: comando ou proprietário do conflito, conforme a variante |
/// Principais métodos: nenhum (tipo de dados).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShortcutOutcome {
    /// Indica uma instalação nova.
    Installed {
        /// Comando gravado no atalho.
        command: String,
    },
    /// Indica que o mesmo comando já estava instalado.
    AlreadyInstalled {
        /// Comando que já estava gravado.
        command: String,
    },
    /// Indica que um comando personalizado foi preservado.
    KeptUserCommand {
        /// Comando personalizado que permaneceu inalterado.
        command: String,
    },
    /// Indica que outra combinação já usa a tecla solicitada.
    Conflict {
        /// Nome do atalho conflitante ou identificação da chave do GNOME Shell.
        owner: String,
    },
    /// Indica que a entrada foi removida.
    Removed {
        /// Comando que estava gravado antes da remoção.
        command: String,
    },
    /// Indica que não havia entrada para remover.
    NotInstalled,
}

/// Erro de leitura, escrita ou interpretação dos valores GVariant.
/// Armazena: mensagem da falha em `GSettings` ou texto ilegível em `Unparsable` |
/// Principais métodos: `Display`, `Error`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ShortcutError {
    /// Falha retornada pela implementação de `GSettings`.
    #[error("gsettings failed: {0}")]
    GSettings(
        /// Mensagem de erro da operação GSettings.
        String,
    ),
    /// Lista de atalhos personalizados que não pode ser interpretada.
    #[error("could not parse the custom shortcut list: {0}")]
    Unparsable(
        /// Texto GVariant original e ilegível.
        String,
    ),
}

/// Seleciona o backend de registro a partir de `current_desktop`.
/// Input: `current_desktop` com a lista de ambientes separada por dois-pontos | Output: backend
/// GNOME, KDE ou manual.
pub fn shortcut_backend(current_desktop: Option<&str>) -> ShortcutBackend {
    let Some(desktop) = current_desktop else {
        return ShortcutBackend::Manual;
    };
    let mut has_gnome = false;
    let mut has_kde = false;
    for item in desktop.split(':').map(str::trim) {
        if item.eq_ignore_ascii_case("GNOME") {
            has_gnome = true;
        } else if item.eq_ignore_ascii_case("KDE") {
            has_kde = true;
        }
    }
    if has_gnome {
        ShortcutBackend::Gnome
    } else if has_kde {
        ShortcutBackend::Kde
    } else {
        ShortcutBackend::Manual
    }
}

/// Produz as instruções em inglês para registrar o comando manualmente.
/// Input: `backend` com o ambiente e `command` com o comando executável | Output: texto de terminal
/// contendo o comando e a combinação `Ctrl+Shift+S`.
pub fn manual_instructions(backend: ShortcutBackend, command: &str) -> String {
    match backend {
        ShortcutBackend::Kde => format!(
            "KDE Plasma: open System Settings > Keyboard > Shortcuts, choose \"Add New\" > \"Command or Script\", enter the command\n  {command}\nand assign Ctrl+Shift+S."
        ),
        ShortcutBackend::Gnome => format!(
            "GNOME: open Settings > Keyboard > View and Customize Shortcuts > Custom Shortcuts, add the command\n  {command}\nand assign Ctrl+Shift+S."
        ),
        ShortcutBackend::Manual => format!(
            "Automatic registration is not available on this desktop. Create a global shortcut in your desktop settings that runs\n  {command}\nfor example with Ctrl+Shift+S."
        ),
    }
}

/// Interpreta uma string GVariant entre aspas simples ou duplas.
/// Input: `chars` com o conteúdo e `start` com o índice da aspa inicial | Output: valor decodificado
/// e índice logo após a aspa final, ou `None` para texto incompleto.
fn parse_quoted(chars: &[char], start: usize) -> Option<(String, usize)> {
    let quote = *chars.get(start)?;
    if quote != '\'' && quote != '"' {
        return None;
    }
    let mut value = String::new();
    let mut index = start + 1;
    while let Some(&ch) = chars.get(index) {
        index += 1;
        if ch == '\\' {
            let escaped = *chars.get(index)?;
            value.push(escaped);
            index += 1;
        } else if ch == quote {
            return Some((value, index));
        } else {
            value.push(ch);
        }
    }
    None
}

/// Ignora espaços em branco e retorna o novo índice.
/// Input: `chars` com o texto e `index` com a posição atual | Output: índice do primeiro caractere
/// não espaçado ou do fim do texto.
fn skip_whitespace(chars: &[char], mut index: usize) -> usize {
    while chars.get(index).is_some_and(|ch| ch.is_whitespace()) {
        index += 1;
    }
    index
}

/// Interpreta uma lista GVariant de strings.
/// Input: `text` com uma lista como `['a', "b"]` e prefixo `@as` opcional | Output: lista decodificada
/// ou `None` quando a sintaxe é inválida.
pub fn parse_strv(text: &str) -> Option<Vec<String>> {
    let mut text = text.trim();
    if let Some(rest) = text.strip_prefix("@as") {
        text = rest.trim();
    }
    if !text.starts_with('[') || !text.ends_with(']') || text.len() < 2 {
        return None;
    }
    let chars: Vec<char> = text[1..text.len() - 1].chars().collect();
    let mut index = skip_whitespace(&chars, 0);
    if index == chars.len() {
        return Some(Vec::new());
    }
    let mut items = Vec::new();
    loop {
        let (item, next) = parse_quoted(&chars, index)?;
        items.push(item);
        index = skip_whitespace(&chars, next);
        if index == chars.len() {
            return Some(items);
        }
        if chars[index] != ',' {
            return None;
        }
        index = skip_whitespace(&chars, index + 1);
        if index == chars.len() {
            return None;
        }
    }
}

/// Codifica um valor como string GVariant entre aspas simples.
/// Input: `value` com o texto original | Output: string GVariant com barra e aspa escapadas.
pub fn format_string(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        if ch == '\\' || ch == '\'' {
            escaped.push('\\');
        }
        escaped.push(ch);
    }
    format!("'{escaped}'")
}

/// Codifica uma lista de strings como lista GVariant.
/// Input: `items` com os valores | Output: `@as []` para lista vazia ou lista entre colchetes.
pub fn format_strv(items: &[String]) -> String {
    if items.is_empty() {
        return "@as []".to_string();
    }
    let values: Vec<String> = items.iter().map(|item| format_string(item)).collect();
    format!("[{}]", values.join(", "))
}

/// Interpreta uma única string GVariant entre aspas simples ou duplas.
/// Input: `text` com a string e espaços opcionais ao redor | Output: valor decodificado ou `None`
/// para aspa inacabada ou lixo depois da aspa final.
pub fn parse_string(text: &str) -> Option<String> {
    let chars: Vec<char> = text.trim().chars().collect();
    let (value, next) = parse_quoted(&chars, 0)?;
    if next == chars.len() {
        Some(value)
    } else {
        None
    }
}

/// Normaliza modificadores e tecla de uma combinação de atalho.
/// Input: `binding` no texto GSettings | Output: combinação canônica ou `None` para valor vazio,
/// `disabled`, modificador desconhecido ou tecla ausente.
pub fn normalize_binding(binding: &str) -> Option<String> {
    let mut rest = binding.trim();
    if rest.is_empty() || rest.eq_ignore_ascii_case("disabled") {
        return None;
    }
    let mut control = false;
    let mut alt = false;
    let mut shift = false;
    let mut super_key = false;
    while let Some(after_open) = rest.strip_prefix('<') {
        let close = after_open.find('>')?;
        let modifier = &after_open[..close];
        if modifier.eq_ignore_ascii_case("control")
            || modifier.eq_ignore_ascii_case("ctrl")
            || modifier.eq_ignore_ascii_case("primary")
        {
            control = true;
        } else if modifier.eq_ignore_ascii_case("alt") {
            alt = true;
        } else if modifier.eq_ignore_ascii_case("shift") {
            shift = true;
        } else if modifier.eq_ignore_ascii_case("super") {
            super_key = true;
        } else {
            return None;
        }
        rest = &after_open[close + 1..];
    }
    if rest.is_empty() {
        return None;
    }
    let mut normalized = String::new();
    for (present, name) in [
        (control, "<Control>"),
        (alt, "<Alt>"),
        (shift, "<Shift>"),
        (super_key, "<Super>"),
    ] {
        if present {
            normalized.push_str(name);
        }
    }
    normalized.push_str(&rest.to_lowercase());
    Some(normalized)
}

/// Monta o comando do atalho com os argumentos fixos do aplikasi.
/// Input: `exe` com o caminho do executável | Output: comando completo, com o executável entre
/// aspas simples quando contém espaço.
pub fn shortcut_command(exe: &str) -> String {
    let executable = if exe.contains(' ') {
        format!("'{exe}'")
    } else {
        exe.to_string()
    };
    format!("{executable} {}", SHORTCUT_ARGS.join(" "))
}

/// Constrói o esquema realocável de um atalho personalizado.
/// Input: `path` com o caminho do atalho | Output: esquema completo.
fn custom_schema(path: &str) -> String {
    format!("{CUSTOM_SCHEMA}:{path}")
}

/// Lê a lista de atalhos personalizados.
/// Input: `gs` com a implementação GSettings | Output: lista decodificada ou erro de leitura e
/// interpretação.
fn read_list(gs: &mut dyn GSettings) -> Result<Vec<String>, ShortcutError> {
    let text = gs
        .get(MEDIA_KEYS_SCHEMA, CUSTOM_LIST_KEY)
        .map_err(ShortcutError::GSettings)?;
    match parse_strv(&text) {
        Some(list) => Ok(list),
        None => Err(ShortcutError::Unparsable(text)),
    }
}

/// Lê uma string de um atalho personalizado, usando vazio quando o valor não pode ser obtido.
/// Input: `gs` com a implementação GSettings, `path` com o atalho e `key` com a chave | Output:
/// string decodificada ou string vazia.
fn read_custom(gs: &mut dyn GSettings, path: &str, key: &str) -> String {
    let value = gs.get(&custom_schema(path), key);
    match value {
        Ok(text) => parse_string(&text).unwrap_or_default(),
        Err(_) => String::new(),
    }
}

/// Procura outro atalho que já use a combinação padrão.
/// Input: `gs` com a implementação GSettings e `list` com os caminhos personalizados | Output:
/// nome ou identificação do proprietário do conflito, ou `None` quando não há conflito.
fn find_conflict(gs: &mut dyn GSettings, list: &[String]) -> Option<String> {
    let wanted = normalize_binding(DEFAULT_BINDING)?;
    for path in list {
        if path == SHORTCUT_PATH {
            continue;
        }
        let binding = read_custom(gs, path, "binding");
        if normalize_binding(&binding).as_deref() == Some(wanted.as_str()) {
            let name = read_custom(gs, path, "name");
            if name.is_empty() {
                return Some(path.clone());
            }
            return Some(name);
        }
    }
    for (schema, key) in BUILTIN_BINDING_KEYS {
        let text = match gs.get(schema, key) {
            Ok(text) => text,
            Err(_) => continue,
        };
        let bindings = parse_strv(&text).unwrap_or_default();
        if bindings
            .iter()
            .any(|binding| normalize_binding(binding).as_deref() == Some(wanted.as_str()))
        {
            return Some(format!("{schema} {key}"));
        }
    }
    None
}

/// Instala o atalho GNOME sem sobrescrever comando personalizado nem combinação em uso.
/// Input: `gs` com a implementação GSettings e `command` com o comando desejado | Output: resultado
/// da instalação ou erro de GSettings.
pub fn install_gnome_shortcut(
    gs: &mut dyn GSettings,
    command: &str,
) -> Result<ShortcutOutcome, ShortcutError> {
    let mut list = read_list(gs)?;
    if list.iter().any(|path| path == SHORTCUT_PATH) {
        let existing = read_custom(gs, SHORTCUT_PATH, "command");
        if existing == command {
            return Ok(ShortcutOutcome::AlreadyInstalled { command: existing });
        }
        return Ok(ShortcutOutcome::KeptUserCommand { command: existing });
    }
    if let Some(owner) = find_conflict(gs, &list) {
        return Ok(ShortcutOutcome::Conflict { owner });
    }
    let schema = custom_schema(SHORTCUT_PATH);
    for (key, value) in [
        ("name", format_string(SHORTCUT_NAME)),
        ("command", format_string(command)),
        ("binding", format_string(DEFAULT_BINDING)),
    ] {
        gs.set(&schema, key, &value)
            .map_err(ShortcutError::GSettings)?;
    }
    list.push(SHORTCUT_PATH.to_string());
    gs.set(MEDIA_KEYS_SCHEMA, CUSTOM_LIST_KEY, &format_strv(&list))
        .map_err(ShortcutError::GSettings)?;
    Ok(ShortcutOutcome::Installed {
        command: command.to_string(),
    })
}

/// Remove o atalho GNOME deste aplikasi e restaura a lista de atalhos personalizados.
/// Input: `gs` com a implementação GSettings | Output: resultado da remoção ou erro de GSettings.
pub fn uninstall_gnome_shortcut(gs: &mut dyn GSettings) -> Result<ShortcutOutcome, ShortcutError> {
    let list = read_list(gs)?;
    if !list.iter().any(|path| path == SHORTCUT_PATH) {
        return Ok(ShortcutOutcome::NotInstalled);
    }
    let command = read_custom(gs, SHORTCUT_PATH, "command");
    let remaining: Vec<String> = list
        .into_iter()
        .filter(|path| path != SHORTCUT_PATH)
        .collect();
    gs.set(MEDIA_KEYS_SCHEMA, CUSTOM_LIST_KEY, &format_strv(&remaining))
        .map_err(ShortcutError::GSettings)?;
    let schema = custom_schema(SHORTCUT_PATH);
    for key in ["name", "command", "binding"] {
        gs.reset(&schema, key).map_err(ShortcutError::GSettings)?;
    }
    Ok(ShortcutOutcome::Removed { command })
}
