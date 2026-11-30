//! Custom CTCP `WOGGLE`: Woggle clients tell each other their version, name
//! colour and language. `WOGGLE v=<version> colour=#rrggbb lang=<xx>`.

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

pub const COMMAND: &str = "WOGGLE";

#[derive(Debug, Clone, Default)]
pub struct Info {
    pub version: Option<String>,
    pub colour: Option<String>,
    pub lang: Option<String>,
}

#[derive(Default)]
struct State {
    /// Lowercased nick -> what that user shared
    info: HashMap<String, Info>,
    /// Our own settings
    own_colour: String,
    own_lang: String,
    show: bool,
    /// Lowercased own nick per server
    own_nicks: HashMap<String, String>,
    /// Local overrides, lowercased nick -> `#rrggbb`
    nick_colours: HashMap<String, String>,
}

/// Bumped whenever our own shared info changes
static GENERATION: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

pub fn generation() -> u64 {
    GENERATION.load(std::sync::atomic::Ordering::Relaxed)
}

const MAX_STORED: usize = 5000;

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    let mut guard = STATE.lock().ok()?;
    Some(f(guard.get_or_insert_with(State::default)))
}

/// `#rrggbb` (lowercase) from user input, `None` if invalid
pub fn normalize_hex(value: &str) -> Option<String> {
    let v = value.trim().trim_start_matches('#');
    let v = if v.len() == 3 {
        v.chars().flat_map(|c| [c, c]).collect::<String>()
    } else {
        v.to_string()
    };
    (v.len() == 6 && v.chars().all(|c| c.is_ascii_hexdigit()))
        .then(|| format!("#{}", v.to_lowercase()))
}

pub fn parse_rgb(hex: &str) -> Option<[u8; 3]> {
    let hex = normalize_hex(hex)?;
    let n = u32::from_str_radix(&hex[1..], 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

/// Apply the settings (call on load and after saving)
pub fn configure(
    name_colour: &str,
    lang: &str,
    show: bool,
    nick_colours: &BTreeMap<String, String>,
) {
    with(|s| {
        let colour = normalize_hex(name_colour).unwrap_or_default();
        if s.own_colour != colour || s.own_lang != lang {
            GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        s.own_colour = colour;
        s.own_lang = lang.to_string();
        s.show = show;
        s.nick_colours = nick_colours
            .iter()
            .filter_map(|(nick, hex)| {
                Some((nick.to_lowercase(), normalize_hex(hex)?))
            })
            .collect();
    });
}

pub fn set_own_nick(server: &str, nick: &str) {
    with(|s| {
        let nick = nick.to_lowercase();
        if s.own_nicks.get(server) != Some(&nick) {
            s.own_nicks.insert(server.to_string(), nick);
        }
    });
}

/// Parameters of our own reply
pub fn reply() -> String {
    with(|s| {
        let mut out = format!("v={}", crate::woggle_update::VERSION);
        if !s.own_colour.is_empty() {
            out.push_str(&format!(" colour={}", s.own_colour));
        }
        if !s.own_lang.is_empty() {
            out.push_str(&format!(" lang={}", s.own_lang));
        }
        out
    })
    .unwrap_or_default()
}

/// Store a reply from `nick`
pub fn record(nick: &str, params: &str) {
    let mut info = Info::default();
    for part in params.split_whitespace() {
        let Some((key, value)) = part.split_once('=') else {
            continue;
        };
        match key {
            "v" => info.version = Some(value.chars().take(32).collect()),
            "colour" => info.colour = normalize_hex(value),
            "lang" => info.lang = Some(value.chars().take(4).collect()),
            _ => {}
        }
    }
    if nick.is_empty() || nick.len() > 64 {
        return;
    }
    log::info!(
        target: "woggle",
        "WOGGLE fra {nick}: {}",
        params.chars().take(120).collect::<String>()
    );
    with(|s| {
        let key = nick.to_lowercase();
        if s.info.len() < MAX_STORED || s.info.contains_key(&key) {
            s.info.insert(key, info);
        }
    });
}

pub fn rename(old: &str, new: &str) {
    with(|s| {
        if let Some(info) = s.info.remove(&old.to_lowercase()) {
            s.info.insert(new.to_lowercase(), info);
        }
    });
}

pub fn info(nick: &str) -> Option<Info> {
    with(|s| s.info.get(&nick.to_lowercase()).cloned()).flatten()
}

/// Colour a nick should be drawn with, `#rrggbb`
pub fn colour_for(nick: &str) -> Option<String> {
    with(|s| {
        let nick = nick.to_lowercase();
        if let Some(hex) = s.nick_colours.get(&nick) {
            return Some(hex.clone());
        }
        if !s.show {
            return None;
        }
        if s.own_nicks.values().any(|own| *own == nick) {
            return (!s.own_colour.is_empty()).then(|| s.own_colour.clone());
        }
        s.info.get(&nick).and_then(|info| info.colour.clone())
    })
    .flatten()
}

fn luminance(rgb: [f32; 3]) -> f32 {
    let lin = |c: f32| {
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2])
}

/// Lighten or darken `colour` until it has a contrast ratio of at least 3
/// against `background` (both 0..1 RGB).
pub fn ensure_contrast(colour: [f32; 3], background: [f32; 3]) -> [f32; 3] {
    let bg = luminance(background);
    let ratio = |c: [f32; 3]| {
        let l = luminance(c);
        (l.max(bg) + 0.05) / (l.min(bg) + 0.05)
    };
    let target = if bg < 0.4 { 1.0 } else { 0.0 };
    let mut out = colour;
    for step in 0..=10 {
        if ratio(out) >= 3.0 {
            break;
        }
        let t = step as f32 / 10.0;
        out = [
            colour[0] + (target - colour[0]) * t,
            colour[1] + (target - colour[1]) * t,
            colour[2] + (target - colour[2]) * t,
        ];
    }
    out
}

/// Swatches for the colour picker: navy-safe (readable on ScoutLink navy and
/// on light themes) colours first.
pub const SWATCHES: [&str; 12] = [
    "#ffcc00", "#99cc00", "#ff6699", "#33ccff", "#ff9933", "#cc99ff",
    "#66ddaa", "#ff5555", "#3399ff", "#009688", "#c2185b", "#7e57c2",
];

pub fn tr(lang: &str, key: &str) -> &'static str {
    let i = match lang {
        "da" => 1,
        "sv" => 2,
        "en" => 3,
        _ => 0,
    };
    let row: [&'static str; 4] = match key {
        "name_colour" => ["Navnefarge", "Navnefarve", "Namnfärg", "Name colour"],
        "name_colour_hint" => [
            "Vises for andre Woggle-brukere",
            "Vises for andre Woggle-brugere",
            "Visas för andra Woggle-användare",
            "Shown to other Woggle users",
        ],
        "no_colour" => ["Ingen", "Ingen", "Ingen", "None"],
        "show_colours" => [
            "Vis Woggle-farger",
            "Vis Woggle-farver",
            "Visa Woggle-färger",
            "Show Woggle colours",
        ],
        _ => ["", "", "", ""],
    };
    row[i]
}
