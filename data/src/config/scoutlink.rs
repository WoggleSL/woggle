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

#[derive(Debug, Clone, PartialEq, Deserialize)]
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
    /// Send ban/kick/op/voice/halfop through ChanServ instead of MODE
    pub chanserv_all: bool,
    /// Own name colour shared with other Woggle users (`#rrggbb`, empty = none)
    pub name_colour: String,
    /// Draw nicks in the colours Woggle users share
    pub show_woggle_colours: bool,
    /// Local colour per nick (`#rrggbb`)
    pub nick_colours: std::collections::BTreeMap<String, String>,
    pub flags: FlagSettings,
    pub ntfy: NtfySettings,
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
            chanserv_all: false,
            name_colour: String::new(),
            show_woggle_colours: true,
            nick_colours: std::collections::BTreeMap::new(),
            flags: FlagSettings::default(),
            ntfy: NtfySettings::default(),
            autoreply: AutoReply::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct FlagSettings {
    pub enabled: bool,
    pub languages: Vec<String>,
    /// Languages allowed per channel (wrong-language flag).
    pub channels: std::collections::BTreeMap<String, Vec<String>>,
    /// Enabled behaviour flags (flood, caps, ...).
    pub behaviour: Vec<String>,
}

impl Default for FlagSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            languages: crate::flags::LANGUAGES
                .iter()
                .map(ToString::to_string)
                .collect(),
            channels: crate::flags::default_channel_languages(),
            behaviour: crate::behaviour::all(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FilterMode {
    #[default]
    Blacklist,
    Whitelist,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ChannelFilter {
    pub mode: FilterMode,
    pub channels: Vec<String>,
}

/// `[scoutlink.ntfy]`: push moderation notifications to the user's topic.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default)]
pub struct NtfySettings {
    pub enabled: bool,
    pub url: String,
    pub topic: String,
    pub token: String,
    /// Enabled flag categories.
    pub categories: Vec<String>,
    pub mentions: bool,
    pub keywords: Vec<String>,
    /// Channel filter for flag and keyword events.
    pub flag_filter: ChannelFilter,
    /// Channel filter for mention events.
    pub mention_filter: ChannelFilter,
}

impl Default for NtfySettings {
    fn default() -> Self {
        Self {
            enabled: false,
            url: "https://ntfy.sh".to_string(),
            topic: String::new(),
            token: String::new(),
            categories: Vec::new(),
            mentions: false,
            keywords: Vec::new(),
            flag_filter: ChannelFilter::default(),
            mention_filter: ChannelFilter::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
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
        "fv_title" => ["Ordlister", "Ordlister", "Ordlistor", "Word lists"],
        "fv_intro" => [
            "Ordene Woggle varsler om, per kategori og språk. Her kan du bare se på dem.",
            "Ordene Woggle advarer om, pr. kategori og sprog. Her kan du kun se på dem.",
            "Orden som Woggle varnar för, per kategori och språk. Här kan du bara titta på dem.",
            "The words Woggle warns about, by category and language. Browse only: editing happens in the editor.",
        ],
        "fv_test" => [
            "Test en melding",
            "Test en besked",
            "Testa ett meddelande",
            "Test a message",
        ],
        "fv_test_hint" => [
            "Skriv en melding for å se hva som treffer",
            "Skriv en besked for at se hvad der rammer",
            "Skriv ett meddelande för att se vad som träffar",
            "Type a message to see what it hits",
        ],
        "fv_no_match" => [
            "Ingen treff",
            "Ingen træffere",
            "Inga träffar",
            "No matches",
        ],
        "fv_open" => ["Åpne", "Åbn", "Öppna", "Open"],
        "fv_open_all" => [
            "Åpne ordlister",
            "Åbn ordlister",
            "Öppna ordlistor",
            "Browse word lists",
        ],
        "fv_all" => ["Alle lister", "Alle lister", "Alla listor", "All lists"],
        "fv_edit" => [
            "Rediger i editor",
            "Rediger i editor",
            "Redigera i editorn",
            "Edit in editor",
        ],
        "fv_recommended" => {
            ["Anbefalt", "Anbefalet", "Rekommenderas", "Recommended"]
        }
        "fv_search" => [
            "Søk i listen",
            "Søg i listen",
            "Sök i listan",
            "Search the list",
        ],
        "fv_any" => ["Alle", "Alle", "Alla", "All"],
        "fv_word" => ["Ord", "Ord", "Ord", "Word"],
        "fv_meaning" => ["Betydning", "Betydning", "Betydelse", "Meaning"],
        "fv_severity" => {
            ["Alvorlighet", "Alvorlighed", "Allvarlighet", "Severity"]
        }
        "fv_of" => ["av", "af", "av", "of"],
        "fv_custom" => [
            "Egendefinert liste (finnes i oppsettsmappen)",
            "Brugerdefineret liste (findes i opsætningsmappen)",
            "Egen lista (finns i inställningsmappen)",
            "Custom list (stored in the config folder)",
        ],
        "fv_click" => [
            "Klikk et tall for å se listen.",
            "Klik på et tal for at se listen.",
            "Klicka på ett tal för att se listan.",
            "Click a number to see the list.",
        ],
        "fv_allow_note" => [
            "Innebygde fraser pluss dine egne. Treff inni disse fraser blir ikke varslet.",
            "Indbyggede udtryk plus dine egne. Træffere inde i disse udtryk giver ikke advarsel.",
            "Inbyggda fraser plus dina egna. Träffar inuti dessa fraser varnar inte.",
            "Built-in phrases plus your own. A hit inside one of these phrases is not flagged.",
        ],
        "fv_more" => [
            "Viser de første 300. Søk for å begrense.",
            "Viser de første 300. Søg for at begrænse.",
            "Visar de första 300. Sök för att begränsa.",
            "Showing the first 300. Search to narrow down.",
        ],
        "fv_empty" => [
            "Ingen oppføringer å vise.",
            "Ingen poster at vise.",
            "Inga poster att visa.",
            "No entries to show.",
        ],
        "list_entries" => ["oppføringer", "poster", "poster", "entries"],
        "list_duplicates" => {
            ["duplikater", "dubletter", "dubbletter", "duplicates"]
        }
        "list_invalid" => [
            "ugyldig regex",
            "ugyldigt regex",
            "ogiltigt regex",
            "invalid regex",
        ],
        "list_line" => ["linje", "linje", "rad", "line"],
        "list_syntax" => [
            "Ett ord eller uttrykk per linje: ord, ord*, *ord eller re:regex. Legg til «# forklaring» og «!1-3» for alvorlighet. Linjer som starter med # er kommentarer.",
            "Ét ord eller udtryk pr. linje: ord, ord*, *ord eller re:regex. Tilføj «# forklaring» og «!1-3» for alvorlighed. Linjer der starter med # er kommentarer.",
            "Ett ord eller uttryck per rad: ord, ord*, *ord eller re:regex. Lägg till «# förklaring» och «!1-3» för allvarlighet. Rader som börjar med # är kommentarer.",
            "One word or phrase per line: word, word*, *word or re:regex. Add \"# meaning\" and \"!1-3\" for severity. Lines starting with # are comments.",
        ],
        "list_plain" => [
            "En oppføring per linje. Tomme linjer hoppes over.",
            "En post pr. linje. Tomme linjer springes over.",
            "En post per rad. Tomma rader hoppas över.",
            "One entry per line. Blank lines are skipped.",
        ],
        "list_find" => [
            "Finn i listen",
            "Find i listen",
            "Sök i listan",
            "Find in list",
        ],
        "list_next" => ["Neste", "Næste", "Nästa", "Next"],
        "list_reset" => [
            "Tilbakestill til standard",
            "Nulstil til standard",
            "Återställ till standard",
            "Reset to default",
        ],
        "list_allow" => [
            "Tillatte fraser",
            "Tilladte udtryk",
            "Tillåtna fraser",
            "Allowed phrases",
        ],
        "list_exempt" => [
            "Unntatte nicker (autosvar)",
            "Undtagne nicks (autosvar)",
            "Undantagna nick (autosvar)",
            "Exempt nicks (auto reply)",
        ],
        "list_replies" => [
            "Autosvar-linjer",
            "Autosvar-linjer",
            "Autosvar-rader",
            "Auto reply lines",
        ],
        "list_altnicks" => [
            "Reserve-nicker",
            "Reserve-nicks",
            "Reservnick",
            "Alternative nicks",
        ],
        "list_autojoin" => [
            "Kanaler som åpnes ved start",
            "Kanaler der åbnes ved start",
            "Kanaler som öppnas vid start",
            "Channels joined at start",
        ],
        "whois_name" => ["Navn", "Navn", "Namn", "Name"],
        "whois_host" => {
            ["Bruker@vert", "Bruger@vært", "Användare@värd", "User@host"]
        }
        "whois_account" => ["Konto", "Konto", "Konto", "Account"],
        "whois_server" => ["Server", "Server", "Server", "Server"],
        "whois_channels" => ["Kanaler", "Kanaler", "Kanaler", "Channels"],
        "whois_idle" => ["Inaktiv", "Inaktiv", "Inaktiv", "Idle"],
        "hour_abbr" => ["t", "t", "tim", "h"],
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
        "m_logs" => ["Programlogg", "Programlog", "Programlogg", "App log"],
        "m_mods" => ["Moderasjon", "Moderation", "Moderering", "Moderation"],
        "m_woglog" => ["Woglog", "Woglog", "Woglog", "Woglog"],
        "m_woglog_tip" => ["Alt Woggle har gjort denne økta", "Alt Woggle har gjort i denne session", "Allt Woggle har gjort den här sessionen", "Everything Woggle has done this session"],
        "m_chat_logs" => ["Chatlogger", "Chatlogs", "Chattloggar", "Chat logs"],
        "m_chat_logs_large" => [
            "Chatlogger – loggene er store",
            "Chatlogs – loggene er store",
            "Chattloggar – loggarna är stora",
            "Chat logs – the logs are large",
        ],
        "m_files" => ["Filoverføringer", "Filoverførsler", "Filöverföringar", "File transfers"],
        "m_discovery" => ["Finn kanaler", "Find kanaler", "Hitta kanaler", "Find channels"],
        "m_monitor" => ["Kanalovervåking", "Kanalovervågning", "Kanalövervakning", "Channel monitor"],
        "m_show_muted" => ["Vis dempede", "Vis dæmpede", "Visa tystade", "Show muted buffers"],
        "m_hide_muted" => ["Skjul dempede", "Skjul dæmpede", "Dölj tystade", "Hide muted buffers"],
        "m_config_editor" => ["Rediger config", "Rediger config", "Redigera config", "Config editor"],
        "m_reload" => ["Last inn config på nytt", "Genindlæs config", "Läs in config igen", "Reload config file"],
        "m_theme" => ["Temaredigering", "Temaredigering", "Temaredigerare", "Theme editor"],
        "m_docs" => ["Woggle-dokumentasjon", "Woggle-dokumentation", "Woggle-dokumentation", "Woggle documentation"],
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
        "chanserv_all" => [
            "Bruk ChanServ til alt",
            "Brug ChanServ til alt",
            "Använd ChanServ till allt",
            "Use ChanServ for everything",
        ],
        "chanserv_all_hint" => [
            "Ban, kick, op, voice og halfop går via ChanServ. Tidsbegrenset unban og kanalmodus bruker fortsatt MODE.",
            "Ban, kick, op, voice og halfop går via ChanServ. Tidsbegrænset unban og kanaltilstand bruger stadig MODE.",
            "Ban, kick, op, voice och halfop går via ChanServ. Tidsbegränsad unban och kanalläge använder fortfarande MODE.",
            "Ban, kick, op, voice and halfop go through ChanServ. Timed unban and channel modes still use MODE.",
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
        "kb_nav" => ["Navigasjon", "Navigation", "Navigering", "Navigation"],
        "kb_buf" => ["Buffere", "Buffere", "Buffertar", "Buffers"],
        "kb_pane" => ["Vinduer og ruter", "Vinduer og ruder", "Fönster och rutor", "Windows and panes"],
        "kb_woggle" => ["Woggle", "Woggle", "Woggle", "Woggle"],
        "connection" => ["Tilkobling", "Forbindelse", "Anslutning", "Connection"],
        "conn_nick" => ["Nick", "Nick", "Nick", "Nick"],
        "conn_alt_nicks" => ["Reserve-nick (komma mellom)", "Reserve-nick (komma imellem)", "Reservnick (komma emellan)", "Alternative nicks (comma separated)"],
        "conn_channels" => ["Kanaler som åpnes automatisk", "Kanaler der åbnes automatisk", "Kanaler som öppnas automatiskt", "Channels to join automatically"],
        "conn_add_channel" => ["Legg til kanal", "Tilføj kanal", "Lägg till kanal", "Add channel"],
        "conn_server" => ["Serveroppføring", "Serverindgang", "Serverpost", "Server entry"],
        "conn_restart_hint" => ["Nick og kanaler brukes neste gang du kobler til.", "Nick og kanaler bruges næste gang du forbinder.", "Nick och kanaler används nästa gång du ansluter.", "Nick and channels are used the next time you connect."],
        "theme_dark" => ["Mørkt tema", "Mørkt tema", "Mörkt tema", "Dark theme"],
        "theme_light" => ["Lyst tema", "Lyst tema", "Ljust tema", "Light theme"],
        "font_size" => ["Skriftstørrelse", "Skriftstørrelse", "Teckenstorlek", "Font size"],
        "timestamp_format" => ["Tidsformat (f.eks. %H:%M)", "Tidsformat (f.eks. %H:%M)", "Tidsformat (t.ex. %H:%M)", "Timestamp format (e.g. %H:%M)"],
        "kb_reset" => ["Tilbakestill til standard", "Nulstil til standard", "Återställ till standard", "Reset to default"],
        "flags_tab" => ["Flagg", "Flag", "Flaggor", "Flags"],
        "flags_enabled" => ["Flagg meldinger som kan trenge en titt", "Flag beskeder, der måske trænger til et kig", "Flagga meddelanden som kan behöva en titt", "Flag messages that may need a look"],
        "flags_hint" => ["Bare et hint. Ingenting skjules eller gjøres automatisk. Ops, IRCops og tjenester flagges ikke.", "Kun et hint. Intet skjules eller gøres automatisk. Ops, IRCops og tjenester flagges ikke.", "Bara ett tips. Inget döljs eller görs automatiskt. Ops, IRCops och tjänster flaggas inte.", "Only a hint. Nothing is hidden or done automatically. Ops, IRCops and services are not flagged."],
        "flags_languages" => ["Språk", "Sprog", "Språk", "Languages"],
        "flags_categories" => ["Kategorier og lister", "Kategorier og lister", "Kategorier och listor", "Categories and lists"],
        "ntfy_tab" => ["ntfy", "ntfy", "ntfy", "ntfy"],
        "ntfy_enabled" => ["Send varsler til ntfy", "Send beskeder til ntfy", "Skicka aviseringar till ntfy", "Send notifications to ntfy"],
        "ntfy_hint" => ["Sendes aldri fra private meldinger eller hemmelige/private kanaler. Kun et kort utdrag rundt det flaggede ordet sendes.", "Sendes aldrig fra private beskeder eller hemmelige/private kanaler. Kun et kort uddrag omkring det markerede ord sendes.", "Skickas aldrig från privata meddelanden eller hemliga/privata kanaler. Bara ett kort utdrag runt det flaggade ordet skickas.", "Never sent from private messages or secret/private channels. Only a short excerpt around the flagged word is sent."],
        "ntfy_url" => ["Server", "Server", "Server", "Server"],
        "ntfy_topic" => ["Emne (topic)", "Emne (topic)", "Ämne (topic)", "Topic"],
        "ntfy_token" => ["Tilgangstoken (valgfri)", "Adgangstoken (valgfri)", "Åtkomsttoken (valfri)", "Access token (optional)"],
        "ntfy_test" => ["Send test", "Send test", "Skicka test", "Send test"],
        "ntfy_test_ok" => ["Testvarsel sendt", "Testbesked sendt", "Testavisering skickad", "Test notification sent"],
        "ntfy_error" => ["Feil", "Fejl", "Fel", "Error"],
        "ntfy_categories" => ["Flaggkategorier som varsler", "Flagkategorier der giver besked", "Flaggkategorier som aviserar", "Flag categories that notify"],
        "ntfy_mentions" => ["Varsle når noen nevner meg", "Giv besked når nogen nævner mig", "Avisera när någon nämner mig", "Notify when someone mentions me"],
        "ntfy_keywords" => ["Egne overvåkede ord", "Egne overvågede ord", "Egna bevakade ord", "Own watch words"],
        "ntfy_flag_filter" => ["Kanaler for flagg og ord", "Kanaler for flag og ord", "Kanaler för flaggor och ord", "Channels for flags and words"],
        "ntfy_mention_filter" => ["Kanaler for omtaler", "Kanaler for omtaler", "Kanaler för omnämnanden", "Channels for mentions"],
        "ntfy_blacklist" => ["Svarteliste", "Sortliste", "Svartlista", "Blacklist"],
        "ntfy_whitelist" => ["Hviteliste", "Hvidliste", "Vitlista", "Whitelist"],
        "flags_add" => ["Legg til", "Tilføj", "Lägg till", "Add"],
        "flags_reset" => ["Tilbakestill til standard", "Nulstil til standard", "Återställ till standard", "Reset to default"],
        "flags_local" => ["Egen liste", "Egen liste", "Egen lista", "Own list"],
        "flags_builtin" => ["Innebygd liste", "Indbygget liste", "Inbyggd lista", "Built-in list"],
        "flag_grooming" => ["Sikkerhet", "Sikkerhed", "Säkerhet", "Safety"],
        "flag_personal" => ["Personlig info", "Personlig info", "Personlig info", "Personal info"],
        "flag_slur" => ["Skjellsord", "Skældsord", "Okvädesord", "Slurs"],
        "flag_sexual" => ["Seksuelt", "Seksuelt", "Sexuellt", "Sexual"],
        "flag_swear" => ["Banning", "Bandeord", "Svordomar", "Swearing"],
        "flag_dating" => ["Dating", "Dating", "Dejting", "Dating"],
        "kb_search" => ["Søk i hurtigtaster", "Søg i genveje", "Sök i kortkommandon", "Search shortcuts"],
        "not_in_channel" => ["Ikke i kanalen", "Ikke i kanalen", "Inte i kanalen", "Not in the channel"],
        "flag_flood" => ["Flom", "Flood", "Flood", "Flood"],
        "flag_caps" => ["Store bokstaver", "Store bogstaver", "Versaler", "Caps"],
        "flag_nickspam" => ["Nick-bytting", "Nick-skift", "Nickbyten", "Nick spam"],
        "flag_joinloop" => ["Inn/ut-loop", "Ind/ud-loop", "In/ut-loop", "Join loop"],
        "flag_banevasion" => ["Ban-unngåelse", "Ban-omgåelse", "Ban-kringgående", "Ban evasion"],
        "flag_pattern" => ["Grooming-mønster", "Grooming-mønster", "Grooming-mönster", "Grooming pattern"],
        "flags_behaviour" => ["Atferd (flom, caps, nick-bytter, ban-unngåelse, grooming-mønster)", "Adfærd (flood, caps, nick-skift, ban-omgåelse, grooming-mønster)", "Beteende (flood, versaler, nickbyten, ban-kringgående, grooming-mönster)", "Behaviour (flood, caps, nick changes, ban evasion, grooming pattern)"],
        "flag_language" => ["Feil språk", "Forkert sprog", "Fel språk", "Wrong language"],
        "flag_lang_tip" => ["Ser ut som {lang} ({chan} er {allowed})", "Ligner {lang} ({chan} er {allowed})", "Ser ut som {lang} ({chan} är {allowed})", "Looks like {lang} ({chan} is {allowed})"],
        "lang_no" => ["norsk", "norsk", "norska", "Norwegian"],
        "lang_da" => ["dansk", "dansk", "danska", "Danish"],
        "lang_sv" => ["svensk", "svensk", "svenska", "Swedish"],
        "lang_en" => ["engelsk", "engelsk", "engelska", "English"],
        "flags_channels" => ["Tillatte språk per kanal", "Tilladte sprog pr. kanal", "Tillåtna språk per kanal", "Allowed languages per channel"],
        "flags_severity" => ["Alvorlighet 1-3", "Alvorlighed 1-3", "Allvarlighet 1-3", "Severity 1-3"],
        "ctcp_client" => ["Klient", "Klient", "Klient", "Client"],
        "ctcp_clock" => ["Klokka", "Klokken", "Klockan", "Time"],
        "ctcp_none" => ["ingen svar", "intet svar", "inget svar", "no reply"],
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
        "menu_tip" => ["Meny", "Menu", "Meny", "Menu"],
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
            "Klikk på en tast og trykk tastene du vil bruke.",
            "Klik på en tast og tryk de taster, du vil bruge.",
            "Klicka på en tangent och tryck de tangenter du vill använda.",
            "Click a key, then press the keys you want to use.",
        ],
        "kb_help_cancel" => ["avbryter,", "afbryder,", "avbryter,", "cancels,"],
        "kb_help_clear" => ["fjerner.", "fjerner.", "tar bort.", "removes."],
        "kb_capture_prompt" => [
            "Trykk tastene...",
            "Tryk tasterne...",
            "Tryck tangenterna...",
            "Press the keys...",
        ],
        "kb_capture_cancel" => [
            "Esc avbryter",
            "Esc afbryder",
            "Esc avbryter",
            "Esc cancels",
        ],
        "kb_unset" => ["ikke satt", "ikke sat", "inte satt", "not set"],
        "kb_unbind_tip" => {
            ["Fjern tast", "Fjern tast", "Ta bort tangent", "Remove key"]
        }
        "kb_reset_all" => [
            "Tilbakestill alle",
            "Nulstil alle",
            "Återställ alla",
            "Reset all",
        ],
        "kb_reset_all_sure" => [
            "Sikker? Klikk igjen",
            "Sikker? Klik igen",
            "Säker? Klicka igen",
            "Sure? Click again",
        ],
        "kb_changed" => ["Endret", "Ændret", "Ändrad", "Changed"],
        "kb_used_by" => [
            "Brukes allerede av",
            "Bruges allerede af",
            "Används redan av",
            "Already used by",
        ],
        "kb_where_keys" => ["Taster", "Taster", "Tangenter", "Keys"],
        "kb_where_hotkeys" => {
            ["hurtigtaster", "hurtigtaster", "snabbtangenter", "hotkeys"]
        }
        "kb_hotkey_word" => {
            ["hurtigtast", "hurtigtast", "snabbtangent", "hotkey"]
        }
        "kb_swap" => ["Bytt", "Byt", "Byt", "Swap"],
        "kb_bare_warn" => [
            "Denne tasten trykkes også når du skriver i chatten, så handlingen kjøres hver gang du skriver tegnet. Bruk Ctrl, Alt eller Super sammen med tasten.",
            "Denne tast trykkes også, når du skriver i chatten, så handlingen køres hver gang, du skriver tegnet. Brug Ctrl, Alt eller Super sammen med tasten.",
            "Den här tangenten trycks också när du skriver i chatten, så åtgärden körs varje gång du skriver tecknet. Använd Ctrl, Alt eller Super tillsammans med tangenten.",
            "This key is also pressed while you type in the chat, so the action runs every time you type the character. Use Ctrl, Alt or Super together with the key.",
        ],
        "kb_bad_key" => [
            "Denne tasten kan ikke brukes som hurtigtast. Prøv en annen.",
            "Denne tast kan ikke bruges som genvej. Prøv en anden.",
            "Den här tangenten kan inte användas som snabbtangent. Prova en annan.",
            "This key cannot be used as a shortcut. Try another.",
        ],
        "kb_conflict_footer" => [
            "Samme tast brukes to ganger. Rett det under Taster før du lagrer.",
            "Samme tast bruges to gange. Ret det under Taster, før du gemmer.",
            "Samma tangent används två gånger. Rätta det under Tangenter innan du sparar.",
            "The same key is used twice. Fix it under Keys before saving.",
        ],
        "save" => ["Lagre", "Gem", "Spara", "Save"],
        "cancel" => ["Avbryt", "Annuller", "Avbryt", "Cancel"],
        "saved" => ["Lagret", "Gemt", "Sparat", "Saved"],
        "invalid_timestamp" => [
            "Ugyldig tidsformat",
            "Ugyldigt tidsformat",
            "Ogiltigt tidsformat",
            "Invalid timestamp format",
        ],
        "invalid_font_size" => [
            "Skriftstørrelsen må være mellom 6 og 72",
            "Skriftstørrelsen skal være mellem 6 og 72",
            "Teckenstorleken måste vara mellan 6 och 72",
            "Font size must be between 6 and 72",
        ],
        "invalid_cooldown" => [
            "Ugyldig ventetid for autosvar (sekunder)",
            "Ugyldig ventetid for autosvar (sekunder)",
            "Ogiltig väntetid för autosvar (sekunder)",
            "Invalid autoreply cooldown (seconds)",
        ],
        "panel_disconnected" => [
            "Ikke koblet til serveren, panelkommandoene ble ikke sendt",
            "Ikke forbundet til serveren, panelkommandoerne blev ikke sendt",
            "Inte ansluten till servern, panelkommandona skickades inte",
            "Not connected to the server, the panel commands were not sent",
        ],
        "panel_line_failed" => [
            "Panelkommando kunne ikke kjøres, ingen ban er registrert",
            "Panelkommando kunne ikke køres, ingen ban er registreret",
            "Panelkommando kunde inte köras, ingen ban är registrerad",
            "Panel command could not be run, no ban was recorded",
        ],
        "slban_nick_only" => [
            "Brukeren er ikke i kanalen, så banen gjelder bare nicket og kan omgås med nytt nick",
            "Brugeren er ikke i kanalen, så banen gælder kun nicket og kan omgås med nyt nick",
            "Användaren finns inte i kanalen, så bannen gäller bara nicket och kan kringgås med nytt nick",
            "The user is not in the channel, so the ban only matches the nick and a nick change avoids it",
        ],
        "invalid_key" => [
            "Ugyldig tast",
            "Ugyldig tast",
            "Ogiltig tangent",
            "Invalid key",
        ],
        "tab_appearance" => ["Utseende", "Udseende", "Utseende", "Appearance"],
        "tab_moderation" => {
            ["Moderasjon", "Moderation", "Moderering", "Moderation"]
        }
        "tab_flags" => ["Flagging", "Flagning", "Flaggning", "Flagging"],
        "tab_alerts" => ["Varsler", "Beskeder", "Aviseringar", "Alerts"],
        "tab_keys" => ["Taster", "Taster", "Tangenter", "Keys"],
        "search_settings" => [
            "Søk i innstillinger",
            "Søg i indstillinger",
            "Sök i inställningar",
            "Search settings",
        ],
        "search_none" => [
            "Ingen innstillinger passer",
            "Ingen indstillinger passer",
            "Inga inställningar passar",
            "No settings match",
        ],
        "badge_default_on" => [
            "standard: på",
            "standard: til",
            "standard: på",
            "default: on",
        ],
        "badge_default_off" => [
            "standard: av",
            "standard: fra",
            "standard: av",
            "default: off",
        ],
        "badge_affects_bans" => [
            "Påvirker alle ban",
            "Påvirker alle ban",
            "Påverkar alla ban",
            "Affects every ban",
        ],
        "badge_reconnect" => [
            "Trenger ny tilkobling",
            "Kræver ny forbindelse",
            "Kräver ny anslutning",
            "Needs reconnect",
        ],
        "unsaved" => [
            "endringer ikke lagret",
            "ændringer ikke gemt",
            "ändringar inte sparade",
            "unsaved changes",
        ],
        "unsaved_one" => [
            "endring ikke lagret",
            "ændring ikke gemt",
            "ändring inte sparad",
            "unsaved change",
        ],
        "discard_q" => [
            "Forkaste endringene?",
            "Kassere ændringerne?",
            "Förkasta ändringarna?",
            "Discard the changes?",
        ],
        "discard" => ["Forkast", "Kassér", "Förkasta", "Discard"],
        "keep_editing" => [
            "Fortsett å redigere",
            "Fortsæt med at redigere",
            "Fortsätt redigera",
            "Keep editing",
        ],
        "sec_panel" => [
            "Moderasjonspanelet",
            "Moderationspanelet",
            "Modereringspanelen",
            "The moderation panel",
        ],
        "sec_actions" => [
            "Hvordan handlinger sendes",
            "Hvordan handlinger sendes",
            "Hur åtgärder skickas",
            "How actions are sent",
        ],
        "sec_nicklist" => {
            ["Nicklisten", "Nicklisten", "Nicklistan", "The nick list"]
        }
        "sec_you" => ["Deg", "Dig", "Dig", "You"],
        "panel_hint" => [
            "Panelet har knapper for advarsel, kick og ban med ferdige begrunnelser.",
            "Panelet har knapper til advarsel, kick og ban med færdige begrundelser.",
            "Panelen har knappar för varning, kick och ban med färdiga motiveringar.",
            "The panel has buttons for warn, kick and ban with ready-made reasons.",
        ],
        "only_when_op_hint" => [
            "Skjuler panelet der du ikke kan bruke det (du har ikke @ foran nicket ditt).",
            "Skjuler panelet, hvor du ikke kan bruge det (du har ikke @ foran dit nick).",
            "Döljer panelen där du inte kan använda den (du har inte @ framför ditt nick).",
            "Hides the panel where you cannot use it (you have no @ in front of your nick).",
        ],
        "nicklist_groups_hint" => [
            "IRCop, operatører, voice (kan snakke i modererte kanaler) og vanlige brukere.",
            "IRCop, operatører, voice (kan skrive i modererede kanaler) og almindelige brugere.",
            "IRCop, operatörer, voice (kan skriva i modererade kanaler) och vanliga användare.",
            "IRCops, operators, voiced users (can talk in moderated channels) and everyone else.",
        ],
        "sidebar_sections_hint" => [
            "Kanaler og brukere får hver sin del i sidepanelet.",
            "Kanaler og brugere får hver deres del i sidepanelet.",
            "Kanaler och användare får var sin del i sidopanelen.",
            "Channels and users get their own section in the sidebar.",
        ],
        "language_hint" => [
            "Språket på knapper, ferdige meldinger og innstillinger.",
            "Sproget på knapper, færdige beskeder og indstillinger.",
            "Språket på knappar, färdiga meddelanden och inställningar.",
            "The language of buttons, ready-made messages and settings.",
        ],
        "theme_title" => ["Tema", "Tema", "Tema", "Theme"],
        "theme_hint" => [
            "Trykk på et kort for å prøve temaet med en gang. Lagre for å beholde det.",
            "Tryk på et kort for at prøve temaet med det samme. Gem for at beholde det.",
            "Klicka på ett kort för att prova temat direkt. Spara för att behålla det.",
            "Click a card to try the theme straight away. Save to keep it.",
        ],
        "mode_dark" => {
            ["Mørk modus", "Mørk tilstand", "Mörkt läge", "Dark mode"]
        }
        "mode_light" => {
            ["Lys modus", "Lys tilstand", "Ljust läge", "Light mode"]
        }
        "theme_in_use" => ["Valgt", "Valgt", "Vald", "Selected"],
        "theme_folder" => [
            "Åpne temamappe",
            "Åbn temamappe",
            "Öppna temamappen",
            "Open theme folder",
        ],
        "theme_folder_hint" => [
            "Egne temaer legges som .toml-filer i denne mappen.",
            "Egne temaer lægges som .toml-filer i denne mappe.",
            "Egna teman läggs som .toml-filer i den här mappen.",
            "Put your own themes in this folder as .toml files.",
        ],
        "font_size_hint" => [
            "Mellom 6 og 72.",
            "Mellem 6 og 72.",
            "Mellan 6 och 72.",
            "Between 6 and 72.",
        ],
        "unit_pt" => ["punkt", "punkt", "punkt", "points"],
        "timestamp_hint" => [
            "For eksempel %H:%M gir 14:05. Tomt = standard.",
            "For eksempel %H:%M giver 14:05. Tomt = standard.",
            "Till exempel %H:%M ger 14:05. Tomt = standard.",
            "For example %H:%M gives 14:05. Empty = default.",
        ],
        "unit_seconds" => ["sekunder", "sekunder", "sekunder", "seconds"],
        "flags_what" => [
            "Et flagg er bare et merke bak meldingen. Ingenting slettes eller skjules, og ingen andre ser det.",
            "Et flag er kun et mærke bag beskeden. Intet slettes eller skjules, og ingen andre ser det.",
            "En flagga är bara ett märke bakom meddelandet. Inget raderas eller döljs, och ingen annan ser den.",
            "A flag is only a mark behind the message. Nothing is deleted or hidden and nobody else sees it.",
        ],
        "flags_lang_hint" => [
            "Språk med hake er på. Hvert språk har egne ordlister.",
            "Sprog med flueben er til. Hvert sprog har egne ordlister.",
            "Språk med bock är på. Varje språk har egna ordlistor.",
            "Languages with a tick are on. Each language has its own word lists.",
        ],
        "flags_list_for" => [
            "Ordliste for",
            "Ordliste for",
            "Ordlista för",
            "Word list for",
        ],
        "flags_words" => ["ord", "ord", "ord", "words"],
        "ntfy_step1" => [
            "Installer appen ntfy",
            "Installer appen ntfy",
            "Installera appen ntfy",
            "Install the ntfy app",
        ],
        "ntfy_step1_hint" => [
            "Gratis, på telefonen din. Last ned fra ntfy.sh.",
            "Gratis, på din telefon. Hent den fra ntfy.sh.",
            "Gratis, till din telefon. Ladda ner från ntfy.sh.",
            "Free, on your phone. Get it from ntfy.sh.",
        ],
        "ntfy_step2" => [
            "Velg et hemmelig kanalnavn",
            "Vælg et hemmeligt kanalnavn",
            "Välj ett hemligt kanalnamn",
            "Pick a secret channel name",
        ],
        "ntfy_step2_hint" => [
            "Skriv samme navn i appen. Bruk noe ingen kan gjette.",
            "Skriv samme navn i appen. Brug noget ingen kan gætte.",
            "Skriv samma namn i appen. Använd något ingen kan gissa.",
            "Type the same name in the app. Use something nobody can guess.",
        ],
        "ntfy_random" => [
            "Lag tilfeldig",
            "Lav tilfældigt",
            "Skapa slumpmässigt",
            "Make a random one",
        ],
        "ntfy_step3" => [
            "Send en prøve",
            "Send en prøve",
            "Skicka ett prov",
            "Send a test",
        ],
        "ntfy_step3_hint" => [
            "Kom den fram på telefonen?",
            "Kom den frem på telefonen?",
            "Kom den fram till telefonen?",
            "Did it arrive on your phone?",
        ],
        "ntfy_step4" => [
            "Hva skal du få varsel om?",
            "Hvad skal du have besked om?",
            "Vad ska du få avisering om?",
            "What should you be notified about?",
        ],
        "select_all" => ["Velg alle", "Vælg alle", "Välj alla", "Select all"],
        "select_none" => ["Ingen", "Ingen", "Inga", "None"],
        "ntfy_where" => [
            "I hvilke kanaler?",
            "I hvilke kanaler?",
            "I vilka kanaler?",
            "In which channels?",
        ],
        "ntfy_all_except" => {
            ["Alle unntatt", "Alle undtagen", "Alla utom", "All except"]
        }
        "ntfy_only" => ["Bare disse", "Kun disse", "Bara dessa", "Only these"],
        "ntfy_where_hint" => [
            "Alle unntatt, med tom liste, betyr alle kanaler.",
            "Alle undtagen, med tom liste, betyder alle kanaler.",
            "Alla utom, med tom lista, betyder alla kanaler.",
            "All except, with an empty list, means every channel.",
        ],
        "ntfy_advanced" => [
            "Avansert: egen ntfy-server og tilgangstoken",
            "Avanceret: egen ntfy-server og adgangstoken",
            "Avancerat: egen ntfy-server och åtkomsttoken",
            "Advanced: own ntfy server and access token",
        ],
        "ntfy_channel_name" => [
            "Kanalnavn i ntfy",
            "Kanalnavn i ntfy",
            "Kanalnamn i ntfy",
            "Channel name in ntfy",
        ],
        "autoreply_hint" => [
            "Woggle svarer i ditt navn. Bruk det når du er opptatt som operatør.",
            "Woggle svarer i dit navn. Brug det, når du er optaget som operatør.",
            "Woggle svarar i ditt namn. Använd det när du är upptagen som operatör.",
            "Woggle replies in your name. Use it when you are busy as an operator.",
        ],
        "autoreply_skip" => [
            "Svar ikke til",
            "Svar ikke til",
            "Svara inte till",
            "Do not reply to",
        ],
        "cooldown_title" => [
            "Vent før samme person får svar igjen",
            "Vent før samme person får svar igen",
            "Vänta innan samma person får svar igen",
            "Wait before the same person gets a reply again",
        ],
        "cooldown_range" => [
            "Mellom 0 og 86400 sekunder",
            "Mellem 0 og 86400 sekunder",
            "Mellan 0 och 86400 sekunder",
            "Between 0 and 86400 seconds",
        ],
        "autoreply_preview" => [
            "Slik ser svaret ut for Nora:",
            "Sådan ser svaret ud for Nora:",
            "Så här ser svaret ut för Nora:",
            "This is what Nora gets:",
        ],
        "conn_hint" => [
            "Endringer her brukes neste gang du kobler til.",
            "Ændringer her bruges næste gang du forbinder.",
            "Ändringar här används nästa gång du ansluter.",
            "Changes here are used the next time you connect.",
        ],
        "servers_hint" => [
            "Navnene i config.toml som ScoutLink-funksjonene gjelder for.",
            "Navnene i config.toml, som ScoutLink-funktionerne gælder for.",
            "Namnen i config.toml som ScoutLink-funktionerna gäller för.",
            "Names in config.toml that the ScoutLink features apply to.",
        ],
        "kb_reset_tip" => [
            "Tilbake til standard",
            "Tilbage til standard",
            "Tillbaka till standard",
            "Back to default",
        ],
        "show_advanced" => ["Vis", "Vis", "Visa", "Show"],
        "hide_advanced" => ["Skjul", "Skjul", "Dölj", "Hide"],
        _ => ["", "", "", ""],
    };
    row[i]
}

/// Keyboard actions shown in the settings window, grouped.
pub const KEYBOARD_ACTIONS: [(&str, &str); 46] = [
    ("nav", "cycle_next_buffer"),
    ("nav", "cycle_previous_buffer"),
    ("nav", "cycle_next_unread_buffer"),
    ("nav", "cycle_previous_unread_buffer"),
    ("nav", "scroll_up_page"),
    ("nav", "scroll_down_page"),
    ("nav", "scroll_to_top"),
    ("nav", "scroll_to_bottom"),
    ("nav", "scroll_to_backlog"),
    ("nav", "focus_up"),
    ("nav", "focus_down"),
    ("nav", "focus_left"),
    ("nav", "focus_right"),
    ("nav", "focus_activate"),
    ("nav", "focus_activate_alt"),
    ("nav", "focus_reply"),
    ("nav", "focus_react"),
    ("nav", "focus_redact"),
    ("buf", "leave_buffer"),
    ("buf", "mark_as_read"),
    ("buf", "search"),
    ("buf", "toggle_nick_list"),
    ("buf", "toggle_topic"),
    ("buf", "show_muted_buffers"),
    ("buf", "hide_muted_buffers"),
    ("pane", "move_up"),
    ("pane", "move_down"),
    ("pane", "move_left"),
    ("pane", "move_right"),
    ("pane", "new_horizontal_buffer"),
    ("pane", "new_vertical_buffer"),
    ("pane", "close_buffer"),
    ("pane", "maximize_buffer"),
    ("pane", "restore_buffer"),
    ("pane", "toggle_sidebar"),
    ("pane", "toggle_fullscreen"),
    ("woggle", "command_bar"),
    ("woggle", "highlights"),
    ("woggle", "logs"),
    ("woggle", "file_transfers"),
    ("woggle", "theme_editor"),
    ("woggle", "open_config_editor"),
    ("woggle", "config_editor_save"),
    ("woggle", "open_config_file"),
    ("woggle", "reload_configuration"),
    ("woggle", "quit_application"),
];

/// Translated label of a keyboard action.
pub fn keybind_label(language: &str, action: &str) -> &'static str {
    let i = match language {
        "da" => 1,
        "sv" => 2,
        "en" => 3,
        _ => 0,
    };
    let row: [&str; 4] = match action {
        "cycle_next_buffer" => ["Neste buffer", "Næste buffer", "Nästa buffert", "Next buffer"],
        "cycle_previous_buffer" => ["Forrige buffer", "Forrige buffer", "Föregående buffert", "Previous buffer"],
        "cycle_next_unread_buffer" => ["Neste uleste buffer", "Næste ulæste buffer", "Nästa olästa buffert", "Next unread buffer"],
        "cycle_previous_unread_buffer" => ["Forrige uleste buffer", "Forrige ulæste buffer", "Föregående olästa buffert", "Previous unread buffer"],
        "scroll_up_page" => ["Bla en side opp", "Rul en side op", "Bläddra en sida upp", "Page up"],
        "scroll_down_page" => ["Bla en side ned", "Rul en side ned", "Bläddra en sida ned", "Page down"],
        "scroll_to_top" => ["Til toppen", "Til toppen", "Till toppen", "Scroll to top"],
        "scroll_to_bottom" => ["Til bunnen", "Til bunden", "Till botten", "Scroll to bottom"],
        "scroll_to_backlog" => ["Til skillet for uleste", "Til skellet for ulæste", "Till olästa-gränsen", "Scroll to backlog marker"],
        "focus_up" => ["Meldingsfokus opp", "Beskedfokus op", "Meddelandefokus upp", "Message focus up"],
        "focus_down" => ["Meldingsfokus ned", "Beskedfokus ned", "Meddelandefokus ned", "Message focus down"],
        "focus_left" => ["Meldingsfokus venstre", "Beskedfokus venstre", "Meddelandefokus vänster", "Message focus left"],
        "focus_right" => ["Meldingsfokus høyre", "Beskedfokus højre", "Meddelandefokus höger", "Message focus right"],
        "focus_activate" => ["Aktiver fokusert melding", "Aktivér fokuseret besked", "Aktivera fokuserat meddelande", "Activate focused message"],
        "focus_activate_alt" => ["Aktiver fokusert melding (alternativ)", "Aktivér fokuseret besked (alternativ)", "Aktivera fokuserat meddelande (alternativ)", "Activate focused message (alternative)"],
        "focus_reply" => ["Svar på melding", "Svar på besked", "Svara på meddelande", "Reply to message"],
        "focus_react" => ["Reager på melding", "Reagér på besked", "Reagera på meddelande", "React to message"],
        "focus_redact" => ["Slett melding", "Slet besked", "Radera meddelande", "Delete message"],
        "leave_buffer" => ["Forlat kanal/samtale", "Forlad kanal/samtale", "Lämna kanal/samtal", "Leave channel/query"],
        "mark_as_read" => ["Marker som lest", "Markér som læst", "Markera som läst", "Mark as read"],
        "search" => ["Søk", "Søg", "Sök", "Search"],
        "toggle_nick_list" => ["Vis/skjul nickliste", "Vis/skjul nickliste", "Visa/dölj nicklista", "Toggle nick list"],
        "toggle_topic" => ["Vis/skjul emne", "Vis/skjul emne", "Visa/dölj ämne", "Toggle topic"],
        "show_muted_buffers" => ["Vis dempede buffere", "Vis dæmpede buffere", "Visa tystade buffertar", "Show muted buffers"],
        "hide_muted_buffers" => ["Skjul dempede buffere", "Skjul dæmpede buffere", "Dölj tystade buffertar", "Hide muted buffers"],
        "move_up" => ["Flytt fokus opp", "Flyt fokus op", "Flytta fokus upp", "Move focus up"],
        "move_down" => ["Flytt fokus ned", "Flyt fokus ned", "Flytta fokus ned", "Move focus down"],
        "move_left" => ["Flytt fokus venstre", "Flyt fokus venstre", "Flytta fokus vänster", "Move focus left"],
        "move_right" => ["Flytt fokus høyre", "Flyt fokus højre", "Flytta fokus höger", "Move focus right"],
        "new_horizontal_buffer" => ["Del vannrett", "Del vandret", "Dela vågrätt", "Split horizontally"],
        "new_vertical_buffer" => ["Del loddrett", "Del lodret", "Dela lodrätt", "Split vertically"],
        "close_buffer" => ["Lukk rute", "Luk rude", "Stäng ruta", "Close pane"],
        "maximize_buffer" => ["Maksimer rute", "Maksimer rude", "Maximera ruta", "Maximize pane"],
        "restore_buffer" => ["Gjenopprett rute", "Gendan rude", "Återställ ruta", "Restore pane"],
        "toggle_sidebar" => ["Vis/skjul sidepanel", "Vis/skjul sidepanel", "Visa/dölj sidopanel", "Toggle sidebar"],
        "toggle_fullscreen" => ["Fullskjerm", "Fuldskærm", "Helskärm", "Fullscreen"],
        "command_bar" => ["Kommandolinje", "Kommandolinje", "Kommandopalett", "Command bar"],
        "highlights" => ["Markeringer", "Fremhævninger", "Markeringar", "Highlights"],
        "logs" => ["Logger", "Logs", "Loggar", "Logs"],
        "file_transfers" => ["Filoverføringer", "Filoverførsler", "Filöverföringar", "File transfers"],
        "theme_editor" => ["Temaredigering", "Temaeditor", "Temaredigerare", "Theme editor"],
        "open_config_editor" => ["Åpne oppsettsredigering", "Åbn opsætningseditor", "Öppna inställningsredigeraren", "Open config editor"],
        "config_editor_save" => ["Lagre i oppsettsredigering", "Gem i opsætningseditor", "Spara i inställningsredigeraren", "Save in config editor"],
        "open_config_file" => ["Åpne oppsettsfil", "Åbn opsætningsfil", "Öppna inställningsfil", "Open config file"],
        "reload_configuration" => ["Last inn oppsett på nytt", "Genindlæs opsætning", "Läs om inställningar", "Reload configuration"],
        "quit_application" => ["Avslutt Woggle", "Afslut Woggle", "Avsluta Woggle", "Quit Woggle"],
        _ => ["", "", "", ""],
    };
    if row[i].is_empty() { "" } else { row[i] }
}

/// Checks one keybind string the way config.toml would read it.
pub fn valid_keybind(value: &str) -> bool {
    #[derive(Deserialize)]
    struct W {
        #[allow(dead_code)]
        k: crate::shortcut::KeyBinds,
    }
    let list: Vec<String> = crate::keybinds::split_list(value)
        .iter()
        .map(|s| format!("{s:?}"))
        .collect();
    toml::from_str::<W>(&format!("k = [{}]", list.join(", "))).is_ok()
}

/// Writes the settings and keybinds into config.toml, keeping comments and
/// everything else as it is. Empty keybind = remove the line (default).
pub fn save(
    path: &Path,
    settings: &ScoutLink,
    keybinds: &[(String, String)],
    extra: &Extra,
    original: &Extra,
) -> Result<(), String> {
    use toml_edit::{Array, DocumentMut, Item, Table, value};

    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut doc: DocumentMut = text.parse().map_err(|e| format!("{e}"))?;

    // A leftover copy of a built-in panel is dropped. A panel written by
    // hand stays, and keeps taking priority over the built-in one.
    if let Some(cm) = doc.get_mut("context_menu").and_then(Item::as_table_mut) {
        let builtin = cm
            .get("panel")
            .and_then(|p| p.get("title"))
            .and_then(Item::as_str)
            .is_some_and(|title| {
                ["no", "da", "sv", "en"].iter().any(|l| {
                    ScoutLink::panel_in(l).is_some_and(|p| p.title == title)
                })
            });
        if builtin {
            cm.remove("panel");
        }
    }

    let strings = |v: &[String]| {
        let mut a = Array::new();
        for s in v {
            a.push(s.as_str());
        }
        a
    };

    let mut t = Table::new();
    t["language"] = value(settings.language.as_str());
    t["servers"] = value(strings(&settings.servers));
    t["panel"] = value(settings.panel);
    t["only_when_op"] = value(settings.only_when_op);
    t["nicklist_groups"] = value(settings.nicklist_groups);
    t["sidebar_sections"] = value(settings.sidebar_sections);
    t["show_woggle"] = value(settings.show_woggle);
    t["chanserv_all"] = value(settings.chanserv_all);
    t["name_colour"] = value(settings.name_colour.as_str());
    t["show_woggle_colours"] = value(settings.show_woggle_colours);
    if !settings.nick_colours.is_empty() {
        let mut nc = Table::new();
        for (nick, hex) in &settings.nick_colours {
            nc[nick.as_str()] = value(hex.as_str());
        }
        t["nick_colours"] = Item::Table(nc);
    }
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
    let mut fl = Table::new();
    fl["enabled"] = value(settings.flags.enabled);
    fl["languages"] = value(strings(&settings.flags.languages));
    let mut chans = Table::new();
    for (channel, langs) in &settings.flags.channels {
        chans[channel.as_str()] = value(strings(langs));
    }
    fl["channels"] = Item::Table(chans);
    fl["behaviour"] = value(strings(&settings.flags.behaviour));
    t["flags"] = Item::Table(fl);
    let n = &settings.ntfy;
    let filter = |f: &ChannelFilter| {
        let mut ft = Table::new();
        ft["mode"] = value(match f.mode {
            FilterMode::Blacklist => "blacklist",
            FilterMode::Whitelist => "whitelist",
        });
        ft["channels"] = value(strings(&f.channels));
        Item::Table(ft)
    };
    let mut nt = Table::new();
    nt["enabled"] = value(n.enabled);
    nt["url"] = value(n.url.as_str());
    nt["topic"] = value(n.topic.as_str());
    nt["token"] = value(n.token.as_str());
    nt["categories"] = value(strings(&n.categories));
    nt["mentions"] = value(n.mentions);
    nt["keywords"] = value(strings(&n.keywords));
    nt["flag_filter"] = filter(&n.flag_filter);
    nt["mention_filter"] = filter(&n.mention_filter);
    t["ntfy"] = Item::Table(nt);
    match doc.get_mut("scoutlink").and_then(Item::as_table_mut) {
        Some(existing) => {
            merge_table(existing, t);
            if settings.nick_colours.is_empty() {
                existing.remove("nick_colours");
            }
        }
        None => doc["scoutlink"] = Item::Table(t),
    }

    extra.apply(original, &mut doc)?;

    if !keybinds.is_empty() {
        if doc.get("keyboard").is_none() {
            doc["keyboard"] = Item::Table(Table::new());
        }
        let kb = doc["keyboard"]
            .as_table_mut()
            .ok_or("[keyboard] is not a table")?;
        for (action, binding) in keybinds {
            let parts = crate::keybinds::split_list(binding);
            match parts.as_slice() {
                [] => {
                    kb.remove(action);
                }
                [one] => kb[action.as_str()] = value(one.as_str()),
                many => {
                    let mut arr = Array::new();
                    for p in many {
                        arr.push(p.as_str());
                    }
                    kb[action.as_str()] = value(arr);
                }
            }
        }
    }

    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = std::path::PathBuf::from(tmp);
    std::fs::write(&tmp, doc.to_string())
        .and_then(|()| std::fs::rename(&tmp, path))
        .map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            e.to_string()
        })?;

    set_woggle_share(settings);
    crate::behaviour::configure(&settings.flags.behaviour);
    crate::ntfy::configure(&settings.ntfy);
    if let Some(dir) = path.parent() {
        crate::flags::reload(
            dir,
            settings.flags.enabled,
            &settings.flags.languages,
            &settings.flags.channels,
        );
    }
    Ok(())
}

/// Copies `src` into `dst` key by key, so comments and keys we don't know
/// about survive. Tables that are plain maps are replaced as a whole.
fn merge_table(dst: &mut toml_edit::Table, src: toml_edit::Table) {
    use toml_edit::Item;
    for (key, item) in src {
        let whole = matches!(key.as_str(), "nick_colours" | "channels");
        match (dst.get_mut(&key).and_then(Item::as_table_mut), item) {
            (Some(d), Item::Table(s)) if !whole => merge_table(d, s),
            (_, item) => dst[key.as_str()] = item,
        }
    }
}

/// Whether `format` is a strftime string config.toml will accept.
pub fn valid_timestamp(format: &str) -> bool {
    chrono::format::StrftimeItems::new(format).parse().is_ok()
}

/// Font size the settings window accepts.
pub fn parse_font_size(size: &str) -> Option<i64> {
    size.trim().parse::<i64>().ok().filter(|n| (6..=72).contains(n))
}

/// A hard to guess ntfy topic name, e.g. `woggle-k3x9m2qd7a4f`.
pub fn random_topic() -> String {
    use rand::prelude::*;

    const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut rng = rand::rng();
    let tail: String = (0..12)
        .map(|_| char::from(CHARS[rng.random_range(0..CHARS.len())]))
        .collect();
    format!("woggle-{tail}")
}

/// Current binding of a keyboard action, as config text.
pub fn current_keybind(keyboard: &super::Keyboard, action: &str) -> String {
    let k = match action {
        "cycle_next_buffer" => &keyboard.cycle_next_buffer,
        "cycle_previous_buffer" => &keyboard.cycle_previous_buffer,
        "cycle_next_unread_buffer" => &keyboard.cycle_next_unread_buffer,
        "cycle_previous_unread_buffer" => &keyboard.cycle_previous_unread_buffer,
        "scroll_up_page" => &keyboard.scroll_up_page,
        "scroll_down_page" => &keyboard.scroll_down_page,
        "scroll_to_top" => &keyboard.scroll_to_top,
        "scroll_to_bottom" => &keyboard.scroll_to_bottom,
        "scroll_to_backlog" => &keyboard.scroll_to_backlog,
        "focus_up" => &keyboard.focus_up,
        "focus_down" => &keyboard.focus_down,
        "focus_left" => &keyboard.focus_left,
        "focus_right" => &keyboard.focus_right,
        "focus_activate" => &keyboard.focus_activate,
        "focus_activate_alt" => &keyboard.focus_activate_alt,
        "focus_reply" => &keyboard.focus_reply,
        "focus_react" => &keyboard.focus_react,
        "focus_redact" => &keyboard.focus_redact,
        "leave_buffer" => &keyboard.leave_buffer,
        "mark_as_read" => &keyboard.mark_as_read,
        "search" => &keyboard.search,
        "toggle_nick_list" => &keyboard.toggle_nick_list,
        "toggle_topic" => &keyboard.toggle_topic,
        "show_muted_buffers" => &keyboard.show_muted_buffers,
        "hide_muted_buffers" => &keyboard.hide_muted_buffers,
        "move_up" => &keyboard.move_up,
        "move_down" => &keyboard.move_down,
        "move_left" => &keyboard.move_left,
        "move_right" => &keyboard.move_right,
        "new_horizontal_buffer" => &keyboard.new_horizontal_buffer,
        "new_vertical_buffer" => &keyboard.new_vertical_buffer,
        "close_buffer" => &keyboard.close_buffer,
        "maximize_buffer" => &keyboard.maximize_buffer,
        "restore_buffer" => &keyboard.restore_buffer,
        "toggle_sidebar" => &keyboard.toggle_sidebar,
        "toggle_fullscreen" => &keyboard.toggle_fullscreen,
        "command_bar" => &keyboard.command_bar,
        "highlights" => &keyboard.highlights,
        "logs" => &keyboard.logs,
        "file_transfers" => &keyboard.file_transfers,
        "theme_editor" => &keyboard.theme_editor,
        "open_config_editor" => &keyboard.open_config_editor,
        "config_editor_save" => &keyboard.config_editor_save,
        "open_config_file" => &keyboard.open_config_file,
        "reload_configuration" => &keyboard.reload_configuration,
        "quit_application" => &keyboard.quit_application,
        _ => return String::new(),
    };
    k.iter()
        .map(crate::keybinds::config_string)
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
    crate::woggle_ctcp::configure(
        &settings.name_colour,
        &settings.language,
        settings.show_woggle_colours,
        &settings.nick_colours,
    );
}

/// Whether the realname for this server should carry the marker.
pub fn share_woggle(server: &str) -> bool {
    WOGGLE_SHARE
        .lock()
        .is_ok_and(|s| s.0 && s.1.iter().any(|n| n == server))
}

/// Settings outside `[scoutlink]` that the settings window edits. They are
/// read from and written to config.toml directly so comments and unknown
/// keys stay as they are.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Extra {
    pub server: String,
    pub nickname: String,
    pub alt_nicks: String,
    pub channels: Vec<String>,
    pub theme_dark: String,
    pub theme_light: String,
    pub font_size: String,
    pub timestamp: String,
}

impl Extra {
    /// Reads the current values. `server` is the config name of the
    /// ScoutLink server entry.
    pub fn load(path: &Path, server: &str) -> Self {
        use toml_edit::DocumentMut;
        let mut extra = Self {
            server: server.to_string(),
            ..Self::default()
        };
        let Some(doc) = std::fs::read_to_string(path)
            .ok()
            .and_then(|t| t.parse::<DocumentMut>().ok())
        else {
            return extra;
        };
        if let Some(entry) = doc
            .get("servers")
            .and_then(|s| s.get(server))
            .and_then(|s| s.as_table_like())
        {
            extra.nickname = entry
                .get("nickname")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string();
            if let Some(list) = entry.get("alt_nicks").and_then(|v| v.as_array()) {
                extra.alt_nicks = list
                    .iter()
                    .filter_map(|v| v.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
            }
            if let Some(list) = entry.get("channels").and_then(|v| v.as_array()) {
                extra.channels = list
                    .iter()
                    .filter_map(channel_name)
                    .collect();
            }
        }
        match doc.get("theme") {
            Some(item) if item.is_str() => {
                let name = item.as_str().unwrap_or_default().to_string();
                extra.theme_dark.clone_from(&name);
                extra.theme_light = name;
            }
            Some(item) => {
                if let Some(t) = item.as_table_like() {
                    let get = |k: &str| {
                        t.get(k)
                            .and_then(|v| v.as_str())
                            .unwrap_or_default()
                            .to_string()
                    };
                    extra.theme_dark = get("dark");
                    extra.theme_light = get("light");
                }
            }
            None => {}
        }
        if let Some(size) = doc
            .get("font")
            .and_then(|f| f.get("size"))
            .and_then(toml_edit::Item::as_integer)
        {
            extra.font_size = size.to_string();
        }
        if let Some(format) = doc
            .get("buffer")
            .and_then(|b| b.get("timestamp"))
            .and_then(|t| t.get("format"))
            .and_then(|v| v.as_str())
        {
            extra.timestamp = format.to_string();
        }
        extra
    }

    /// Theme names in the themes folder next to config.toml.
    pub fn themes(path: &Path) -> Vec<String> {
        let mut names: Vec<String> = path
            .parent()
            .map(|p| p.join("themes"))
            .and_then(|dir| std::fs::read_dir(dir).ok())
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter_map(|e| {
                let p = e.path();
                (p.extension().is_some_and(|x| x == "toml"))
                    .then(|| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
                    .flatten()
            })
            .collect();
        names.sort();
        names
    }

    /// Writes the fields that differ from `original`.
    fn apply(
        &self,
        original: &Self,
        doc: &mut toml_edit::DocumentMut,
    ) -> Result<(), String> {
        use toml_edit::{Array, Item, Table, value};

        let ensure = |doc: &mut toml_edit::DocumentMut, key: &str| {
            if doc.get(key).is_none() {
                doc[key] = Item::Table(Table::new());
            }
        };

        // Server entry.
        let server_changed = self.nickname != original.nickname
            || self.alt_nicks != original.alt_nicks
            || self.channels != original.channels;
        if server_changed && !self.server.is_empty() {
            ensure(doc, "servers");
            let servers = doc["servers"]
                .as_table_like_mut()
                .ok_or("[servers] is not a table")?;
            if servers.get(&self.server).is_none() {
                servers.insert(&self.server, Item::Table(Table::new()));
            }
            let entry = servers
                .get_mut(&self.server)
                .and_then(Item::as_table_like_mut)
                .ok_or("server entry is not a table")?;
            if self.nickname != original.nickname && !self.nickname.trim().is_empty() {
                entry.insert("nickname", value(self.nickname.trim()));
            }
            if self.alt_nicks != original.alt_nicks {
                let list: Vec<&str> = self
                    .alt_nicks
                    .split([',', ' '])
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .collect();
                if list.is_empty() {
                    entry.remove("alt_nicks");
                } else {
                    let mut arr = Array::new();
                    for n in list {
                        arr.push(n);
                    }
                    entry.insert("alt_nicks", value(arr));
                }
            }
            if self.channels != original.channels {
                // Keep entries (such as muted ones) that stay in the list.
                let old: Vec<Item> = entry
                    .get("channels")
                    .and_then(Item::as_array)
                    .map_or_default(|a| {
                        a.iter().map(|v| Item::Value(v.clone())).collect()
                    });
                let mut arr = Array::new();
                for name in &self.channels {
                    let kept = old.iter().find_map(|item| {
                        let v = item.as_value()?;
                        (channel_name(v).as_deref() == Some(name.as_str()))
                            .then(|| v.clone())
                    });
                    match kept {
                        Some(v) => arr.push(v),
                        None => arr.push(name.as_str()),
                    }
                }
                entry.insert("channels", value(arr));
            }
        }

        // Theme.
        if self.theme_dark != original.theme_dark
            || self.theme_light != original.theme_light
        {
            let (d, l) = (&self.theme_dark, &self.theme_light);
            if !d.is_empty() && d == l {
                doc["theme"] = value(d.as_str());
            } else if !d.is_empty() && !l.is_empty() {
                let mut t = toml_edit::InlineTable::new();
                t.insert("light", l.as_str().into());
                t.insert("dark", d.as_str().into());
                doc["theme"] = value(t);
            }
        }

        if self.font_size != original.font_size
            && let Some(n) = parse_font_size(&self.font_size)
        {
            ensure(doc, "font");
            doc["font"]["size"] = value(n);
        }

        if self.timestamp != original.timestamp
            && !self.timestamp.trim().is_empty()
        {
            if !valid_timestamp(self.timestamp.trim()) {
                return Err(format!(
                    "invalid timestamp format: {}",
                    self.timestamp.trim()
                ));
            }
            ensure(doc, "buffer");
            if doc["buffer"].get("timestamp").is_none() {
                doc["buffer"]["timestamp"] = Item::Table(Table::new());
            }
            doc["buffer"]["timestamp"]["format"] = value(self.timestamp.trim());
        }

        Ok(())
    }
}

pub(crate) fn channel_name(v: &toml_edit::Value) -> Option<String> {
    v.as_str().map(ToString::to_string).or_else(|| {
        v.as_inline_table()
            .and_then(|t| t.get("name"))
            .and_then(|n| n.as_str())
            .map(ToString::to_string)
    })
}

impl ScoutLink {
    /// Name of a list, for window titles and buttons.
    pub fn list_title(&self, kind: &crate::lists::ListKind) -> String {
        use crate::lists::ListKind;
        match kind {
            ListKind::Flag { category, language } => format!(
                "{} ({})",
                self.flag_label(category),
                language.to_uppercase()
            ),
            ListKind::Allow => self.t("list_allow").to_string(),
            ListKind::AutoReplyExempt => self.t("list_exempt").to_string(),
            ListKind::AutoReplyLines => self.t("list_replies").to_string(),
            ListKind::NtfyKeywords => self.t("ntfy_keywords").to_string(),
            ListKind::AltNicks => self.t("list_altnicks").to_string(),
            ListKind::AutoJoin => self.t("list_autojoin").to_string(),
        }
    }

    /// Translated name of a flag category.
    pub fn flag_label(&self, category: &str) -> &'static str {
        match category {
            "grooming" => self.t("flag_grooming"),
            "personal" => self.t("flag_personal"),
            "slur" => self.t("flag_slur"),
            "sexual" => self.t("flag_sexual"),
            "swear" => self.t("flag_swear"),
            "dating" => self.t("flag_dating"),
            crate::flags::LANGUAGE => self.t("flag_language"),
            crate::behaviour::FLOOD => self.t("flag_flood"),
            crate::behaviour::CAPS => self.t("flag_caps"),
            crate::behaviour::NICKSPAM => self.t("flag_nickspam"),
            crate::behaviour::JOINLOOP => self.t("flag_joinloop"),
            crate::behaviour::BANEVASION => self.t("flag_banevasion"),
            crate::behaviour::PATTERN => self.t("flag_pattern"),
            _ => "",
        }
    }

    /// Translated language name (no, da, sv, en).
    pub fn language_name(&self, code: &str) -> &'static str {
        self.t(&format!("lang_{code}"))
    }
}

/// ChanServ command for a single-nick access mode (`+o`, `-v`, ...), if any.
pub fn chanserv_access(mode: &str, channel: &str, nick: &str) -> Option<String> {
    let verb = match mode {
        "+o" => "OP",
        "-o" => "DEOP",
        "+v" => "VOICE",
        "-v" => "DEVOICE",
        "+h" => "HALFOP",
        "-h" => "DEHALFOP",
        _ => return None,
    };
    Some(format!("PRIVMSG ChanServ :{verb} {channel} {nick}"))
}

/// Rewrites panel lines for "Use ChanServ for everything":
/// `/mode #c +b mask` followed by a ChanServ KICK becomes one ChanServ BAN
/// (which bans and kicks), and single-nick op/voice/halfop modes become the
/// ChanServ commands. Unbans (`-b`) and other modes stay MODE: ChanServ UNBAN
/// only lifts bans on yourself and has no timed form.
pub fn via_chanserv(lines: Vec<String>) -> Vec<String> {
    let mut out = Vec::with_capacity(lines.len());
    let mut iter = lines.into_iter().peekable();
    while let Some(line) = iter.next() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        let is_mode = parts.first().is_some_and(|c| c.eq_ignore_ascii_case("/mode"));
        if is_mode && parts.len() == 4 && parts[2] == "+b" {
            let channel = parts[1].to_string();
            if let Some(next) = iter.peek()
                && let Some(rest) =
                    next.strip_prefix(&format!("/raw PRIVMSG ChanServ :KICK {channel} "))
            {
                let rest = rest.to_string();
                iter.next();
                out.push(format!("/raw PRIVMSG ChanServ :BAN {channel} {rest}"));
                continue;
            }
        }
        if is_mode && parts.len() == 4
            && let Some(text) = chanserv_access(parts[2], parts[1], parts[3])
        {
            out.push(format!("/raw {text}"));
            continue;
        }
        out.push(line);
    }
    out
}

#[cfg(test)]
mod chanserv_tests {
    use super::via_chanserv;

    #[test]
    fn ban_kick_becomes_chanserv_ban() {
        let out = via_chanserv(vec![
            "/mode #norge +b *!per@scout.se".into(),
            "/raw PRIVMSG ChanServ :KICK #norge Per Ikke flood ( regler )".into(),
            "/delay 600".into(),
            "/mode #norge -b *!per@scout.se".into(),
            "/mode #norge +v Kari".into(),
        ]);
        assert_eq!(
            out,
            vec![
                "/raw PRIVMSG ChanServ :BAN #norge Per Ikke flood ( regler )".to_string(),
                "/delay 600".into(),
                "/mode #norge -b *!per@scout.se".into(),
                "/raw PRIVMSG ChanServ :VOICE #norge Kari".into(),
            ]
        );
    }
}

#[cfg(test)]
mod save_tests {
    use super::*;

    fn run(text: &str) -> String {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, text).unwrap();
        let extra = Extra::default();
        save(&path, &ScoutLink::default(), &[], &extra, &extra).unwrap();
        assert!(!dir.path().join("config.toml.tmp").exists());
        std::fs::read_to_string(&path).unwrap()
    }

    #[test]
    fn keeps_custom_panel_and_unknown_keys() {
        let out = run(
            "[context_menu.panel]\ntitle = \"Mine\"\n\n[scoutlink]\n# keep me\nextra_key = 1\n",
        );
        assert!(out.contains("title = \"Mine\""));
        assert!(out.contains("# keep me"));
        assert!(out.contains("extra_key = 1"));
        assert!(out.contains("language"));
    }

    #[test]
    fn drops_builtin_panel_copy() {
        let title = ScoutLink::panel_in("en").unwrap().title.clone();
        let out = run(&format!("[context_menu.panel]\ntitle = {title:?}\n"));
        assert!(!out.contains("context_menu"));
    }

    #[test]
    fn validates_inputs() {
        assert!(!valid_timestamp("%Q"));
        assert!(valid_timestamp("%H:%M"));
        assert_eq!(parse_font_size("5"), None);
        assert_eq!(parse_font_size("14"), Some(14));
    }
}
