//! ScoutLink settings: `[scoutlink]` in config.toml.
//!
//! The right-click panel for every language is built into the program
//! (generated from the Red Scripts ScoutLink `scripts.yaml`), so the config
//! only needs `language = "no"`.

use std::path::Path;

use serde::Deserialize;

use super::context_menu::Panel;

pub const LANGUAGES: [(&str, &str); 4] = [
    ("no", "Norsk"),
    ("da", "Dansk"),
    ("sv", "Svenska"),
    ("en", "English"),
];

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ScoutLink {
    pub language: String,
    /// Servers (config names) the ScoutLink features apply to.
    pub servers: Vec<String>,
    pub panel: bool,
    pub only_when_op: bool,
    pub nicklist_groups: bool,
    pub sidebar_sections: bool,
    pub show_woggle: bool,
    pub autoreply: AutoReply,
}

impl Default for ScoutLink {
    fn default() -> Self {
        Self {
            language: "no".to_string(),
            servers: vec!["scoutlink".to_string()],
            panel: true,
            only_when_op: false,
            nicklist_groups: true,
            sidebar_sections: true,
            show_woggle: true,
            autoreply: AutoReply::default(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct AutoReply {
    pub enabled: bool,
    /// Nicks that never get the auto reply (case-insensitive).
    pub exempt: Vec<String>,
    pub exempt_ops: bool,
    pub exempt_ircops: bool,
    pub exempt_voiced: bool,
    /// Seconds before the same nick gets the reply again.
    pub cooldown: u64,
    /// `{nick}` is replaced with the sender's nick.
    pub lines: Vec<String>,
}

#[derive(Deserialize)]
struct Defaults {
    exempt: Vec<String>,
    lines: Vec<String>,
}

fn defaults() -> Defaults {
    toml::from_str(include_str!("../../../scoutlink/autoreply.toml"))
        .expect("built-in autoreply.toml")
}

impl Default for AutoReply {
    fn default() -> Self {
        let d = defaults();
        Self {
            enabled: false,
            exempt: d.exempt,
            exempt_ops: true,
            exempt_ircops: true,
            exempt_voiced: false,
            cooldown: 600,
            lines: d.lines,
        }
    }
}

#[derive(Deserialize)]
struct PanelFile {
    context_menu: PanelWrap,
}

#[derive(Deserialize)]
struct PanelWrap {
    panel: Panel,
}

impl ScoutLink {
    pub fn applies_to(&self, server: &str) -> bool {
        self.servers.iter().any(|s| s == server)
    }

    /// The built-in right-click panel in the chosen language.
    pub fn builtin_panel(&self) -> Option<Panel> {
        if !self.panel {
            return None;
        }
        let source = match self.language.as_str() {
            "da" => include_str!("../../../scoutlink/panel-da.toml"),
            "sv" => include_str!("../../../scoutlink/panel-sv.toml"),
            "en" => include_str!("../../../scoutlink/panel-en.toml"),
            _ => include_str!("../../../scoutlink/panel-no.toml"),
        };
        let mut panel = toml::from_str::<PanelFile>(source).ok()?.context_menu.panel;
        panel.servers.clone_from(&self.servers);
        panel.only_when_op = self.only_when_op;
        Some(panel)
    }

    /// The built-in panel in any language (for a one-off language switch).
    pub fn panel_in(language: &str) -> Option<&'static Panel> {
        static ALL: std::sync::OnceLock<
            std::collections::HashMap<&'static str, Panel>,
        > = std::sync::OnceLock::new();
        ALL.get_or_init(|| {
            [
                ("no", include_str!("../../../scoutlink/panel-no.toml")),
                ("da", include_str!("../../../scoutlink/panel-da.toml")),
                ("sv", include_str!("../../../scoutlink/panel-sv.toml")),
                ("en", include_str!("../../../scoutlink/panel-en.toml")),
            ]
            .into_iter()
            .filter_map(|(language, source)| {
                toml::from_str::<PanelFile>(source)
                    .ok()
                    .map(|file| (language, file.context_menu.panel))
            })
            .collect()
        })
        .get(language)
    }

    /// Small UI texts in the chosen language.
    pub fn t(&self, key: &str) -> &'static str {
        text(&self.language, key)
    }

    /// Quick chat categories (starters first) in the chosen language.
    pub fn quickchat(&self) -> &'static [QuickCategory] {
        static ALL: std::sync::OnceLock<
            std::collections::HashMap<String, Vec<QuickCategory>>,
        > = std::sync::OnceLock::new();
        let all = ALL.get_or_init(|| {
            toml::from_str(include_str!("../../../scoutlink/quick.toml"))
                .unwrap_or_default()
        });
        all.get(self.language.as_str())
            .or_else(|| all.get("no"))
            .map_or(&[], Vec::as_slice)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct QuickCategory {
    pub name: String,
    pub items: Vec<(String, String)>,
}

pub fn text(language: &str, key: &str) -> &'static str {
    let i = match language {
        "da" => 1,
        "sv" => 2,
        "en" => 3,
        _ => 0,
    };
    let row: [&str; 4] = match key {
        "whois_title" => ["WHOIS", "WHOIS", "WHOIS", "WHOIS"],
        "whois_name" => ["Navn", "Navn", "Namn", "Name"],
        "whois_host" => ["Bruker@vert", "Bruger@vært", "Användare@värd", "User@host"],
        "whois_account" => ["Konto", "Konto", "Konto", "Account"],
        "whois_server" => ["Server", "Server", "Server", "Server"],
        "whois_channels" => ["Kanaler", "Kanaler", "Kanaler", "Channels"],
        "whois_idle" => ["Inaktiv", "Inaktiv", "Inaktiv", "Idle"],
        "whois_signon" => ["Pålogget", "Logget ind", "Inloggad", "Signed on"],
        "whois_ago" => ["siden", "siden", "sedan", "ago"],
        "whois_secure" => ["Kryptert (TLS)", "Krypteret (TLS)", "Krypterad (TLS)", "Secure (TLS)"],
        "whois_ircop" => ["IRCop", "IRCop", "IRCop", "IRCop"],
        "whois_away" => ["Borte", "Væk", "Borta", "Away"],
        "whois_certfp" => ["Sertifikat", "Certifikat", "Certifikat", "Certificate"],
        "whois_actual" => ["Faktisk vert", "Faktisk vært", "Faktisk värd", "Actual host"],
        "whois_close" => ["Lukk", "Luk", "Stäng", "Close"],
        "channels" => ["Kanaler", "Kanaler", "Kanaler", "Channels"],
        "starters" => ["Hurtigprat", "Hurtig snak", "Snabbchatt", "Quick chat"],
        "m_settings" => ["Woggle-innstillinger", "Woggle-indstillinger", "Woggle-inställningar", "Woggle settings"],
        "m_command_bar" => ["Kommandolinje", "Kommandolinje", "Kommandopalett", "Command bar"],
        "m_search" => ["Søk", "Søg", "Sök", "Search"],
        "m_highlights" => ["Markeringer", "Fremhævninger", "Markeringar", "Highlights"],
        "m_logs" => ["Logger", "Logs", "Loggar", "Logs"],
        "m_files" => ["Filoverføringer", "Filoverførsler", "Filöverföringar", "File transfers"],
        "m_discovery" => ["Finn kanaler", "Find kanaler", "Hitta kanaler", "Find channels"],
        "m_monitor" => ["Kanalovervåking", "Kanalovervågning", "Kanalövervakning", "Channel monitor"],
        "m_show_muted" => ["Vis dempede", "Vis dæmpede", "Visa tystade", "Show muted buffers"],
        "m_hide_muted" => ["Skjul dempede", "Skjul dæmpede", "Dölj tystade", "Hide muted buffers"],
        "m_config_editor" => ["Rediger config", "Rediger config", "Redigera config", "Config editor"],
        "m_reload" => ["Last inn config på nytt", "Genindlæs config", "Läs in config igen", "Reload config file"],
        "m_theme" => ["Temaredigering", "Temaredigering", "Temaredigerare", "Theme editor"],
        "m_docs" => ["Halloy-dokumentasjon", "Halloy-dokumentation", "Halloy-dokumentation", "Halloy documentation"],
        "m_about" => ["Om Woggle", "Om Woggle", "Om Woggle", "About Woggle"],
        "m_quit" => ["Avslutt Woggle", "Afslut Woggle", "Avsluta Woggle", "Quit Woggle"],
        "ctcp_version_menu" => ["Hvilken klient? (VERSION)", "Hvilken klient? (VERSION)", "Vilken klient? (VERSION)", "Which client? (VERSION)"],
        "ctcp_time_menu" => ["Lokal tid (TIME)", "Lokal tid (TIME)", "Lokal tid (TIME)", "Local time (TIME)"],
        "ctcp_version_reply" => ["bruker", "bruger", "använder", "uses"],
        "ctcp_time_reply" => ["Klokka hos", "Klokken hos", "Klockan hos", "Time for"],
        "show_woggle" => [
            "Vis at jeg bruker Woggle",
            "Vis at jeg bruger Woggle",
            "Visa att jag använder Woggle",
            "Show that I use Woggle",
        ],
        "show_woggle_hint" => [
            "Andre Woggle-brukere ser en liten markering ved nicket ditt (gjelder neste gang du kobler til).",
            "Andre Woggle-brugere ser en lille markering ved dit nick (gælder næste gang du forbinder).",
            "Andra Woggle-användare ser en liten markering vid ditt nick (gäller nästa gång du ansluter).",
            "Other Woggle users see a small marker by your nick (applies next time you connect).",
        ],
        "woggle_user" => ["Bruker Woggle", "Bruger Woggle", "Använder Woggle", "Uses Woggle"],
        "whois_nick" => ["Nick", "Nick", "Nick", "Nick"],
        "whois_ident" => ["Ident", "Ident", "Ident", "Ident"],
        "whois_hostname" => ["Vert", "Vært", "Värd", "Host"],
        "this_channel" => ["kanalen", "kanalen", "kanalen", "the channel"],
        "quick_hint" => [
            "Klikk for å sende i kanalen",
            "Klik for at sende i kanalen",
            "Klicka för att skicka i kanalen",
            "Click to send in the channel",
        ],
        "users" => ["Brukere", "Brugere", "Användare", "Users"],
        "ircops" => ["IRCop", "IRCop", "IRCop", "IRCops"],
        "ops" => ["Operatører", "Operatører", "Operatörer", "Operators"],
        "voiced" => ["Voice", "Voice", "Voice", "Voiced"],
        "members" => ["Brukere", "Brugere", "Användare", "Users"],
        "settings" => [
            "ScoutLink-innstillinger",
            "ScoutLink-indstillinger",
            "ScoutLink-inställningar",
            "ScoutLink settings",
        ],
        "general" => ["Generelt", "Generelt", "Allmänt", "General"],
        "autoreply" => ["Autosvar", "Autosvar", "Autosvar", "Auto reply"],
        "keyboard" => ["Tastatur", "Tastatur", "Tangentbord", "Keyboard"],
        "language" => ["Språk", "Sprog", "Språk", "Language"],
        "servers" => [
            "Servere (navn i config)",
            "Servere (navn i config)",
            "Servrar (namn i config)",
            "Servers (config names)",
        ],
        "panel" => [
            "Vis ScoutLink-panelet når du høyreklikker et nick",
            "Vis ScoutLink-panelet, når du højreklikker et nick",
            "Visa ScoutLink-panelen när du högerklickar ett nick",
            "Show the ScoutLink panel when you right-click a nick",
        ],
        "only_when_op" => [
            "Bare når jeg er op i kanalen",
            "Kun når jeg er op i kanalen",
            "Bara när jag är op i kanalen",
            "Only when I am op in the channel",
        ],
        "nicklist_groups" => [
            "Del nicklisten i IRCop, operatører, voice og brukere",
            "Del nicklisten i IRCop, operatører, voice og brugere",
            "Dela nicklistan i IRCop, operatörer, voice och användare",
            "Group the nick list into IRCops, operators, voiced and users",
        ],
        "sidebar_sections" => [
            "Skill kanaler og brukere i sidepanelet",
            "Adskil kanaler og brugere i sidepanelet",
            "Skilj kanaler och användare i sidopanelen",
            "Separate channels and users in the sidebar",
        ],
        "autoreply_enabled" => [
            "Svar automatisk på private meldinger",
            "Svar automatisk på private beskeder",
            "Svara automatiskt på privata meddelanden",
            "Reply automatically to private messages",
        ],
        "exempt_ops" => [
            "Ikke svar operatører",
            "Svar ikke operatører",
            "Svara inte operatörer",
            "Don't reply to operators",
        ],
        "exempt_ircops" => [
            "Ikke svar IRCops",
            "Svar ikke IRCops",
            "Svara inte IRCops",
            "Don't reply to IRCops",
        ],
        "exempt_voiced" => [
            "Ikke svar brukere med voice",
            "Svar ikke brugere med voice",
            "Svara inte användare med voice",
            "Don't reply to voiced users",
        ],
        "exempt" => [
            "Får aldri autosvar (ett nick per linje)",
            "Får aldrig autosvar (ét nick pr. linje)",
            "Får aldrig autosvar (ett nick per rad)",
            "Never auto-reply to (one nick per line)",
        ],
        "cooldown" => [
            "Sekunder før samme nick får svar igjen",
            "Sekunder før samme nick får svar igen",
            "Sekunder innan samma nick får svar igen",
            "Seconds before the same nick gets a reply again",
        ],
        "lines" => [
            "Svaret ({nick} blir nicket, én melding per linje)",
            "Svaret ({nick} bliver nicket, én besked pr. linje)",
            "Svaret ({nick} blir nicket, ett meddelande per rad)",
            "The reply ({nick} becomes the nick, one message per line)",
        ],
        "keyboard_help" => [
            "Skriv for eksempel ctrl+shift+up. Tomt felt = standard. Flere: skill med komma.",
            "Skriv for eksempel ctrl+shift+up. Tomt felt = standard. Flere: adskil med komma.",
            "Skriv till exempel ctrl+shift+up. Tomt fält = standard. Flera: skilj med komma.",
            "Type for example ctrl+shift+up. Empty = default. Several: separate with commas.",
        ],
        "save" => ["Lagre", "Gem", "Spara", "Save"],
        "cancel" => ["Avbryt", "Annuller", "Avbryt", "Cancel"],
        "saved" => ["Lagret", "Gemt", "Sparat", "Saved"],
        "invalid_key" => [
            "Ugyldig tast",
            "Ugyldig tast",
            "Ogiltig tangent",
            "Invalid key",
        ],
        _ => ["", "", "", ""],
    };
    row[i]
}

/// Keyboard actions shown in the settings window (tiling first).
pub const KEYBOARD_ACTIONS: [&str; 20] = [
    "move_up",
    "move_down",
    "move_left",
    "move_right",
    "new_horizontal_buffer",
    "new_vertical_buffer",
    "close_buffer",
    "maximize_buffer",
    "restore_buffer",
    "cycle_next_buffer",
    "cycle_previous_buffer",
    "cycle_next_unread_buffer",
    "cycle_previous_unread_buffer",
    "leave_buffer",
    "toggle_nick_list",
    "toggle_sidebar",
    "toggle_topic",
    "toggle_fullscreen",
    "command_bar",
    "reload_configuration",
];

/// Checks one keybind string the way config.toml would read it.
pub fn valid_keybind(value: &str) -> bool {
    #[derive(Deserialize)]
    struct W {
        #[allow(dead_code)]
        k: crate::shortcut::KeyBinds,
    }
    let list: Vec<String> = value
        .split(',')
        .map(|s| format!("{:?}", s.trim()))
        .collect();
    toml::from_str::<W>(&format!("k = [{}]", list.join(", "))).is_ok()
}

/// Writes the settings and keybinds into config.toml, keeping comments and
/// everything else as it is. Empty keybind = remove the line (default).
pub fn save(
    path: &Path,
    settings: &ScoutLink,
    keybinds: &[(String, String)],
) -> Result<(), String> {
    use toml_edit::{Array, DocumentMut, Item, Table, value};

    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut doc: DocumentMut = text.parse().map_err(|e| format!("{e}"))?;

    // The built-in panel replaces an old hand-written one.
    if let Some(cm) = doc.get_mut("context_menu").and_then(Item::as_table_mut) {
        cm.remove("panel");
    }

    let strings = |v: &[String]| {
        let mut a = Array::new();
        for s in v {
            a.push(s.as_str());
        }
        a
    };

    set_woggle_share(settings);
    let mut t = Table::new();
    t["language"] = value(settings.language.as_str());
    t["servers"] = value(strings(&settings.servers));
    t["panel"] = value(settings.panel);
    t["only_when_op"] = value(settings.only_when_op);
    t["nicklist_groups"] = value(settings.nicklist_groups);
    t["sidebar_sections"] = value(settings.sidebar_sections);
    t["show_woggle"] = value(settings.show_woggle);
    let a = &settings.autoreply;
    let mut ar = Table::new();
    ar["enabled"] = value(a.enabled);
    ar["exempt"] = value(strings(&a.exempt));
    ar["exempt_ops"] = value(a.exempt_ops);
    ar["exempt_ircops"] = value(a.exempt_ircops);
    ar["exempt_voiced"] = value(a.exempt_voiced);
    ar["cooldown"] = value(i64::try_from(a.cooldown).unwrap_or(600));
    ar["lines"] = value(strings(&a.lines));
    t["autoreply"] = Item::Table(ar);
    doc["scoutlink"] = Item::Table(t);

    if !keybinds.is_empty() {
        if doc.get("keyboard").is_none() {
            doc["keyboard"] = Item::Table(Table::new());
        }
        let kb = doc["keyboard"]
            .as_table_mut()
            .ok_or("[keyboard] is not a table")?;
        for (action, binding) in keybinds {
            let parts: Vec<&str> = binding
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect();
            match parts.as_slice() {
                [] => {
                    kb.remove(action);
                }
                [one] => kb[action.as_str()] = value(*one),
                many => {
                    let mut arr = Array::new();
                    for p in many {
                        arr.push(*p);
                    }
                    kb[action.as_str()] = value(arr);
                }
            }
        }
    }

    std::fs::write(path, doc.to_string()).map_err(|e| e.to_string())
}

/// Current binding of a keyboard action, as config text.
pub fn current_keybind(keyboard: &super::Keyboard, action: &str) -> String {
    let k = match action {
        "move_up" => &keyboard.move_up,
        "move_down" => &keyboard.move_down,
        "move_left" => &keyboard.move_left,
        "move_right" => &keyboard.move_right,
        "new_horizontal_buffer" => &keyboard.new_horizontal_buffer,
        "new_vertical_buffer" => &keyboard.new_vertical_buffer,
        "close_buffer" => &keyboard.close_buffer,
        "maximize_buffer" => &keyboard.maximize_buffer,
        "restore_buffer" => &keyboard.restore_buffer,
        "cycle_next_buffer" => &keyboard.cycle_next_buffer,
        "cycle_previous_buffer" => &keyboard.cycle_previous_buffer,
        "cycle_next_unread_buffer" => &keyboard.cycle_next_unread_buffer,
        "cycle_previous_unread_buffer" => {
            &keyboard.cycle_previous_unread_buffer
        }
        "leave_buffer" => &keyboard.leave_buffer,
        "toggle_nick_list" => &keyboard.toggle_nick_list,
        "toggle_sidebar" => &keyboard.toggle_sidebar,
        "toggle_topic" => &keyboard.toggle_topic,
        "toggle_fullscreen" => &keyboard.toggle_fullscreen,
        "command_bar" => &keyboard.command_bar,
        "reload_configuration" => &keyboard.reload_configuration,
        _ => return String::new(),
    };
    k.iter()
        .map(crate::shortcut::KeyBind::as_config_string)
        .map(|s| {
            // Display uses arrow glyphs, the config parser wants names.
            s.replace('↑', "up")
                .replace('↓', "down")
                .replace('←', "left")
                .replace('→', "right")
        })
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Marker appended to the realname so other Woggle users can spot each other.
pub const WOGGLE_MARK: &str = "\u{b7}woggle";

static WOGGLE_SHARE: std::sync::Mutex<(bool, Vec<String>)> =
    std::sync::Mutex::new((false, Vec::new()));

/// Remember the current setting for use when a connection registers.
pub fn set_woggle_share(settings: &ScoutLink) {
    if let Ok(mut share) = WOGGLE_SHARE.lock() {
        *share = (settings.show_woggle, settings.servers.clone());
    }
}

/// Whether the realname for this server should carry the marker.
pub fn share_woggle(server: &str) -> bool {
    WOGGLE_SHARE
        .lock()
        .is_ok_and(|s| s.0 && s.1.iter().any(|n| n == server))
}
