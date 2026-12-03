//! Moderator coordination between Woggle clients: claims on nicks, a shared
//! table of timed bans with persistent unbans, takeover of overdue unbans and
//! per-moderator action counts. Carried over CTCP `WOGGLE` subcommands.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// Claims expire after this many seconds
pub const CLAIM_TTL: u64 = 120;
/// A claim is re-announced after this many seconds while the panel is open
const CLAIM_REFRESH: u64 = 90;
/// Shared bans must be overdue this long before anyone takes over
pub const TAKEOVER_BASE: u64 = 60;
/// Extra wait per rank
pub const TAKEOVER_STEP: u64 = 30;
const MAX_BANS: usize = 300;
const MAX_BANS_PER_SENDER: usize = 40;
const MAX_CLAIMS: usize = 500;
const MAX_PEERS: usize = 500;
const MAX_AHEAD: u64 = 30 * 24 * 3600;
const RETRY_SECS: u64 = 20;
/// How many times an unban is sent before it is reported as failed
const MAX_TRIES: u32 = 3;
/// A shared ban must expire at least this far ahead when it arrives
const MIN_AHEAD: u64 = 30;
/// How long an observed `MODE +b` can vouch for a shared ban
const SEEN_TTL: u64 = 600;
const MAX_SEEN: usize = 1000;
/// Stats replies are only accepted this long after we asked
const STATS_REPLY_WINDOW: u64 = 120;
const OUTBOX_MAX: usize = 100;

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Msg {
    Claim { channel: String, nick: String },
    Release { channel: String, nick: String },
    Ban {
        id: String,
        channel: String,
        mask: String,
        expires: u64,
        owner: String,
    },
    Unban { id: String, by: String },
    Takeover { id: String, by: String },
    StatsReq,
    Stats(Stats),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stats {
    pub warns: u32,
    pub kicks: u32,
    pub bans: u32,
    pub flags: u32,
    pub since: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ban {
    pub id: String,
    pub server: String,
    pub channel: String,
    pub mask: String,
    pub expires: u64,
    pub owner: String,
    #[serde(default)]
    pub mine: bool,
    #[serde(skip)]
    pub done: bool,
    #[serde(skip)]
    pub manual: bool,
    #[serde(skip)]
    pub attempt: u64,
    #[serde(skip)]
    pub tries: u32,
    /// The unban was sent `MAX_TRIES` times without the `-b` being seen
    #[serde(skip)]
    pub failed: bool,
    /// Another moderator's ban that this client saw being set in the channel
    /// by its owner. Only verified bans are ever taken over.
    #[serde(skip)]
    pub verified: bool,
}

/// How a `CTCP WOGGLE` message arrived
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    /// A CTCP request (PRIVMSG)
    Query,
    /// A CTCP reply (NOTICE)
    Reply,
}

fn ok_nick(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 32
        && s.chars().all(|c| !c.is_whitespace() && !c.is_control() && c != ',')
}

fn ok_channel(s: &str) -> bool {
    s.len() >= 2
        && s.len() <= 50
        && (s.starts_with('#') || s.starts_with('&'))
        && s.chars().all(|c| !c.is_whitespace() && !c.is_control() && c != ',')
}

fn ok_mask(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 120
        && s.chars().all(|c| !c.is_whitespace() && !c.is_control())
}

fn ok_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 32
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Parse the parameters of a coordination subcommand, validating every field
pub fn parse(params: &str) -> Option<Msg> {
    let mut it = params.split_whitespace();
    let cmd = it.next()?.to_ascii_uppercase();
    let rest: Vec<&str> = it.collect();
    match (cmd.as_str(), rest.as_slice()) {
        ("CLAIM", [c, n]) if ok_channel(c) && ok_nick(n) => Some(Msg::Claim {
            channel: (*c).to_string(),
            nick: (*n).to_string(),
        }),
        ("RELEASE", [c, n]) if ok_channel(c) && ok_nick(n) => {
            Some(Msg::Release {
                channel: (*c).to_string(),
                nick: (*n).to_string(),
            })
        }
        ("BAN", [id, c, m, e, o])
            if ok_id(id) && ok_channel(c) && ok_mask(m) && ok_nick(o) =>
        {
            Some(Msg::Ban {
                id: (*id).to_string(),
                channel: (*c).to_string(),
                mask: (*m).to_string(),
                expires: e.parse().ok()?,
                owner: (*o).to_string(),
            })
        }
        ("UNBAN", [id, by]) if ok_id(id) && ok_nick(by) => Some(Msg::Unban {
            id: (*id).to_string(),
            by: (*by).to_string(),
        }),
        ("TAKEOVER", [id, by]) if ok_id(id) && ok_nick(by) => {
            Some(Msg::Takeover {
                id: (*id).to_string(),
                by: (*by).to_string(),
            })
        }
        ("STATS?", []) => Some(Msg::StatsReq),
        ("STATS", fields) => {
            let mut s = Stats::default();
            for f in fields {
                let (k, v) = f.split_once('=')?;
                match k {
                    "warns" => s.warns = v.parse().ok()?,
                    "kicks" => s.kicks = v.parse().ok()?,
                    "bans" => s.bans = v.parse().ok()?,
                    "flags" => s.flags = v.parse().ok()?,
                    "since" if v.len() == 10 => s.since = v.to_string(),
                    _ => {}
                }
            }
            Some(Msg::Stats(s))
        }
        _ => None,
    }
}

/// Whether the first word of CTCP WOGGLE parameters is a coordination command
pub fn is_command(params: &str) -> bool {
    params.split_whitespace().next().is_some_and(|w| {
        matches!(
            w.to_ascii_uppercase().as_str(),
            "CLAIM" | "RELEASE" | "BAN" | "UNBAN" | "TAKEOVER" | "STATS?"
                | "STATS"
        )
    })
}

/// Only channel operators / half-operators and IRC operators may steer others
pub fn sender_allowed(op_or_halfop: bool, ircop: bool) -> bool {
    op_or_halfop || ircop
}

/// Eligible clients ordered for takeover: owner excluded, case-folded order
pub fn ranking(owner: &str, eligible: &[String]) -> Vec<String> {
    let owner = owner.to_lowercase();
    let mut out: Vec<String> = eligible
        .iter()
        .map(|n| n.to_lowercase())
        .filter(|n| *n != owner)
        .collect();
    out.sort();
    out.dedup();
    out
}

pub fn takeover_delay(rank: usize) -> u64 {
    TAKEOVER_BASE + TAKEOVER_STEP * rank as u64
}

/// Whether the client at `rank` should take over now
pub fn takeover_due(now: u64, expires: u64, rank: usize) -> bool {
    now >= expires.saturating_add(takeover_delay(rank))
}

#[derive(Debug, Clone)]
pub struct Out {
    pub server: String,
    pub channel: String,
    pub params: String,
}

/// A `MODE -b` the client must send now
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Due {
    pub channel: String,
    pub mask: String,
}

#[derive(Default)]
struct State {
    loaded: bool,
    bans: Vec<Ban>,
    /// (server, channel, nick) lowercased -> (holder, unix seconds)
    claims: HashMap<(String, String, String), (String, u64)>,
    own_claims: HashMap<(String, String, String), u64>,
    own_nicks: HashMap<String, String>,
    stats: Stats,
    peers: HashMap<(String, String), (String, Stats)>,
    outbox: Vec<Out>,
    stats_wanted: Vec<String>,
    stats_asked: u64,
    counter: u64,
    /// Bans seen set in channels: (server, channel, mask) lowercased ->
    /// (setter lowercased, unix seconds)
    seen: HashMap<(String, String, String), (String, u64)>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn bans_path() -> std::path::PathBuf {
    crate::environment::data_dir().join("woggle_bans.json")
}

fn stats_path() -> std::path::PathBuf {
    crate::environment::data_dir().join("woggle_stats.json")
}

fn today() -> String {
    chrono::Utc::now().format("%Y-%m-%d").to_string()
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut guard = STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let s = guard.get_or_insert_with(State::default);
    if !s.loaded {
        s.loaded = true;
        if !cfg!(test)
            && let Some(mut list) = read_json::<Vec<Ban>>(&bans_path())
        {
            for b in &mut list {
                b.mine = true;
            }
            s.bans = list;
        }
        if !cfg!(test) {
            s.stats = read_json(&stats_path()).unwrap_or_default();
        }
        if s.stats.since.is_empty() {
            s.stats.since = today();
        }
    }
    f(s)
}

fn read_json<T: serde::de::DeserializeOwned>(
    path: &std::path::Path,
) -> Option<T> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => {
            log::error!(
                target: "woggle",
                "Kunne ikke lese {}: {e}",
                path.display()
            );
            return None;
        }
    };
    match serde_json::from_str(&text) {
        Ok(v) => Some(v),
        Err(e) => {
            log::error!(
                target: "woggle",
                "Ugyldig JSON i {}: {e}",
                path.display()
            );
            // keep the broken file instead of overwriting it on the next save
            let _ = std::fs::rename(path, path.with_extension("json.bad"));
            None
        }
    }
}

fn write_json(path: std::path::PathBuf, text: String) {
    if cfg!(test) {
        return;
    }
    if let Err(e) = write_atomic(&path, &text) {
        log::error!(
            target: "woggle",
            "Kunne ikke skrive {}: {e}",
            path.display()
        );
    }
}

fn write_atomic(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

fn save_bans(s: &State) {
    let mine: Vec<&Ban> =
        s.bans.iter().filter(|b| b.mine && !b.done).collect();
    if let Ok(text) = serde_json::to_string_pretty(&mine) {
        write_json(bans_path(), text);
    }
}

fn save_stats(s: &State) {
    if let Ok(text) = serde_json::to_string_pretty(&s.stats) {
        write_json(stats_path(), text);
    }
}

fn push_out(s: &mut State, server: &str, channel: &str, params: String) {
    if s.outbox.len() < OUTBOX_MAX {
        s.outbox.push(Out {
            server: server.to_string(),
            channel: channel.to_string(),
            params,
        });
    }
}

pub fn set_own_nick(server: &str, nick: &str) {
    with(|s| {
        s.own_nicks.insert(server.to_string(), nick.to_lowercase());
    });
}

fn own(s: &State, server: &str) -> String {
    s.own_nicks.get(server).cloned().unwrap_or_default()
}

/// Next outgoing broadcast for this server
pub fn take_out(server: &str) -> Option<Out> {
    with(|s| {
        let i = s.outbox.iter().position(|o| o.server == server)?;
        Some(s.outbox.remove(i))
    })
}

// Claims

fn claim_key(server: &str, channel: &str, nick: &str) -> (String, String, String) {
    (server.to_string(), channel.to_lowercase(), nick.to_lowercase())
}

/// Called while the panel for `nick` is shown: announce a claim (rate-limited)
pub fn claim_wanted(server: &str, channel: &str, nick: &str) {
    let t = now();
    with(|s| {
        let key = claim_key(server, channel, nick);
        let me = own(s, server);
        if let Some((holder, at)) = s.claims.get(&key)
            && t < at + CLAIM_TTL
            && holder.to_lowercase() != me
        {
            return;
        }
        if s.own_claims.get(&key).is_some_and(|at| t < at + CLAIM_REFRESH) {
            return;
        }
        if s.own_claims.len() >= MAX_CLAIMS {
            s.own_claims.clear();
        }
        s.own_claims.insert(key, t);
        push_out(s, server, channel, format!("CLAIM {channel} {nick}"));
    });
}

pub fn release(server: &str, channel: &str, nick: &str) {
    with(|s| {
        if s.own_claims.remove(&claim_key(server, channel, nick)).is_some() {
            push_out(s, server, channel, format!("RELEASE {channel} {nick}"));
        }
    });
}

/// Another moderator's live claim on `nick`
pub fn claimed_by(server: &str, channel: &str, nick: &str) -> Option<String> {
    let t = now();
    with(|s| {
        let me = own(s, server);
        s.claims
            .get(&claim_key(server, channel, nick))
            .filter(|(by, at)| t < at + CLAIM_TTL && by.to_lowercase() != me)
            .map(|(by, _)| by.clone())
    })
}

pub fn claim_text(lang: &str, by: &str, nick: &str) -> String {
    match lang {
        "da" => format!("{by} h\u{e5}ndterer {nick}"),
        "sv" => format!("{by} hanterar {nick}"),
        "en" => format!("{by} is handling {nick}"),
        _ => format!("{by} h\u{e5}ndterer {nick}"),
    }
}

// Bans

/// Record a timed ban of ours (persisted) and tell the other moderators
pub fn register_ban(
    server: &str,
    channel: &str,
    mask: &str,
    expires: u64,
    owner: &str,
) {
    with(|s| {
        s.counter += 1;
        let id = format!("{:x}{:x}", now(), s.counter);
        s.bans.push(Ban {
            id: id.clone(),
            server: server.to_string(),
            channel: channel.to_string(),
            mask: mask.to_string(),
            expires,
            owner: owner.to_string(),
            mine: true,
            done: false,
            manual: false,
            attempt: 0,
            tries: 0,
            failed: false,
            verified: true,
        });
        save_bans(s);
        push_out(
            s,
            server,
            channel,
            format!("BAN {id} {channel} {mask} {expires} {owner}"),
        );
        log::info!(
            target: "woggle",
            "Tidsbegrenset ban lagret: {mask} i {channel} til {expires}"
        );
    });
}

pub fn active_bans() -> Vec<Ban> {
    with(|s| {
        let mut v: Vec<Ban> =
            s.bans.iter().filter(|b| !b.done).cloned().collect();
        v.sort_by_key(|b| b.expires);
        v
    })
}

/// "Unban now" from the list
pub fn unban_now(id: &str) {
    with(|s| {
        if let Some(b) = s.bans.iter_mut().find(|b| b.id == id) {
            b.manual = true;
        }
    });
}

/// Decide what to do about bans on this server. `eligible(channel)` lists the
/// op/halfop Woggle nicks in the channel (including us, if we are one).
pub fn due(
    server: &str,
    me: &str,
    t: u64,
    eligible: impl Fn(&str) -> Vec<String>,
) -> Vec<Due> {
    with(|s| {
        let me_lc = me.to_lowercase();
        let mut out = Vec::new();
        let mut broadcasts = Vec::new();
        for b in s
            .bans
            .iter_mut()
            .filter(|b| b.server == server && !b.done && !b.failed)
        {
            if t < b.attempt + RETRY_SECS {
                continue;
            }
            let ours = b.mine || b.owner.to_lowercase() == me_lc;
            if !b.manual && ours && t < b.expires {
                continue;
            }
            if !b.manual
                && !ours
                && (!b.verified || t < b.expires + TAKEOVER_BASE)
            {
                continue;
            }
            let elig = eligible(&b.channel);
            if !elig.iter().any(|n| n.to_lowercase() == me_lc) {
                continue;
            }
            let verb = if b.manual || ours {
                "UNBAN"
            } else {
                match ranking(&b.owner, &elig)
                    .iter()
                    .position(|n| *n == me_lc)
                {
                    Some(k) if takeover_due(t, b.expires, k) => "TAKEOVER",
                    _ => continue,
                }
            };
            if b.tries >= MAX_TRIES {
                b.failed = true;
                log::warn!(
                    target: "woggle",
                    "Ban {} i {} ble ikke opphevet etter {} forsøk",
                    b.mask, b.channel, b.tries
                );
                continue;
            }
            b.attempt = t;
            b.tries += 1;
            if verb == "TAKEOVER" {
                log::info!(
                    target: "woggle",
                    "Overtar unban av {} i {} (eier {})",
                    b.mask, b.channel, b.owner
                );
            } else {
                log::info!(
                    target: "woggle",
                    "Opphever ban {} i {}",
                    b.mask, b.channel
                );
            }
            out.push(Due {
                channel: b.channel.clone(),
                mask: b.mask.clone(),
            });
            broadcasts.push((
                b.channel.clone(),
                format!("{verb} {} {me}", b.id),
            ));
        }
        for (channel, params) in broadcasts {
            push_out(s, server, &channel, params);
        }
        out
    })
}

// Incoming commands

/// Handle a command from `sender`. `allowed(channel)` says whether the sender
/// is op/halfop there, `op_somewhere` whether they are op/halfop in any channel
/// we share. Returns false if the text was not a command.
///
/// Nothing here trusts a message on its own word: claims and shared bans
/// need the sender to be op in that channel, a shared ban only becomes
/// eligible for takeover once this client has seen it set (`observe_mode`),
/// and bans are only treated as lifted when the `MODE -b` is seen. Stats go
/// to and come from ops only.
pub fn handle(
    server: &str,
    sender: &str,
    params: &str,
    via: Via,
    op_somewhere: bool,
    allowed: impl Fn(&str) -> bool,
) -> bool {
    if !is_command(params) {
        return false;
    }
    let Some(msg) = parse(params) else {
        return true;
    };
    let t = now();
    let sender_lc = sender.to_lowercase();
    with(|s| match msg {
        Msg::Claim { channel, nick } => {
            if via != Via::Query || !allowed(&channel) {
                return;
            }
            if s.claims.len() >= MAX_CLAIMS {
                s.claims.retain(|_, (_, at)| t < *at + CLAIM_TTL);
                if s.claims.len() >= MAX_CLAIMS {
                    return;
                }
            }
            let key = claim_key(server, &channel, &nick);
            // The first live claim wins
            if let Some((holder, at)) = s.claims.get(&key)
                && t < at + CLAIM_TTL
                && holder.to_lowercase() != sender_lc
            {
                return;
            }
            s.claims.insert(key, (sender.to_string(), t));
        }
        Msg::Release { channel, nick } => {
            if via != Via::Query || !allowed(&channel) {
                return;
            }
            let key = claim_key(server, &channel, &nick);
            if s.claims
                .get(&key)
                .is_some_and(|(h, _)| h.to_lowercase() == sender_lc)
            {
                s.claims.remove(&key);
            }
        }
        Msg::Ban { id, channel, mask, expires, owner } => {
            let owner_lc = owner.to_lowercase();
            if via != Via::Query
                || !allowed(&channel)
                || owner_lc != sender_lc
                || expires < t + MIN_AHEAD
                || expires > t + MAX_AHEAD
                || s.bans.len() >= MAX_BANS
                || s.bans.iter().any(|b| b.id == id && b.server == server)
                || s
                    .bans
                    .iter()
                    .filter(|b| b.owner.to_lowercase() == owner_lc)
                    .count()
                    >= MAX_BANS_PER_SENDER
            {
                return;
            }
            let verified = seen_by(s, server, &channel, &mask, &owner_lc, t);
            s.bans.push(Ban {
                id,
                server: server.to_string(),
                channel,
                mask,
                expires,
                owner,
                mine: false,
                done: false,
                manual: false,
                attempt: 0,
                tries: 0,
                failed: false,
                verified,
            });
        }
        Msg::Unban { id, by } | Msg::Takeover { id, by } => {
            // Only a note: the ban stays in the list until the MODE -b is
            // actually seen in the channel.
            if via != Via::Query {
                return;
            }
            if let Some(b) = s
                .bans
                .iter()
                .find(|b| b.id == id && b.server == server && !b.done)
                && allowed(&b.channel)
            {
                log::info!(
                    target: "woggle",
                    "{sender} meldte {} opphevet av {by}",
                    b.mask
                );
            }
        }
        Msg::StatsReq => {
            if via == Via::Query
                && op_somewhere
                && s.stats_wanted.len() < 50
                && !sender.is_empty()
                && !s.stats_wanted.iter().any(|n| n == sender)
            {
                s.stats_wanted.push(sender.to_string());
            }
        }
        Msg::Stats(stats) => {
            if via != Via::Reply
                || !op_somewhere
                || t >= s.stats_asked + STATS_REPLY_WINDOW
            {
                return;
            }
            let key = (server.to_string(), sender_lc);
            if s.peers.len() < MAX_PEERS || s.peers.contains_key(&key) {
                s.peers.insert(key, (sender.to_string(), stats));
            }
        }
    });
    true
}

fn seen_key(server: &str, channel: &str, mask: &str) -> (String, String, String) {
    (server.to_string(), channel.to_lowercase(), mask.to_lowercase())
}

/// Whether `mask` was seen set in `channel` recently by `owner`
fn seen_by(
    s: &State,
    server: &str,
    channel: &str,
    mask: &str,
    owner_lc: &str,
    t: u64,
) -> bool {
    s.seen
        .get(&seen_key(server, channel, mask))
        .is_some_and(|(setter, at)| {
            t < at + SEEN_TTL && setter == owner_lc
        })
}

/// A ban mode seen in a channel. `setter` is the nick that set it (None for
/// the server). `+b` can verify shared bans, `-b` ends every ban on the mask.
pub fn observe_mode(
    server: &str,
    channel: &str,
    setter: Option<&str>,
    add: bool,
    mask: &str,
) {
    let t = now();
    let key = seen_key(server, channel, mask);
    with(|s| {
        if add {
            let Some(setter) = setter.map(str::to_lowercase) else {
                return;
            };
            if s.seen.len() >= MAX_SEEN {
                s.seen.retain(|_, (_, at)| t < *at + SEEN_TTL);
                if s.seen.len() >= MAX_SEEN {
                    return;
                }
            }
            for b in s.bans.iter_mut().filter(|b| {
                !b.mine
                    && !b.verified
                    && seen_key(&b.server, &b.channel, &b.mask) == key
            }) {
                let owner = b.owner.to_lowercase();
                b.verified = setter == owner;
            }
            s.seen.insert(key, (setter, t));
        } else {
            s.seen.remove(&key);
            let mut mine = false;
            for b in s.bans.iter_mut().filter(|b| {
                !b.done && seen_key(&b.server, &b.channel, &b.mask) == key
            }) {
                b.done = true;
                mine |= b.mine;
            }
            if mine {
                save_bans(s);
            }
            s.bans.retain(|b| !b.done);
        }
    });
}

// Stats

pub fn count(warns: u32, kicks: u32, bans: u32, flags: u32) {
    if warns + kicks + bans + flags == 0 {
        return;
    }
    with(|s| {
        s.stats.warns += warns;
        s.stats.kicks += kicks;
        s.stats.bans += bans;
        s.stats.flags += flags;
        save_stats(s);
    });
}

pub fn own_stats() -> Stats {
    with(|s| s.stats.clone())
}

pub fn stats_params() -> String {
    let st = own_stats();
    format!(
        "STATS warns={} kicks={} bans={} flags={} since={}",
        st.warns, st.kicks, st.bans, st.flags, st.since
    )
}

/// Nicks that asked for our stats (the client answers them)
pub fn take_stats_requests() -> Vec<String> {
    with(|s| {
        let (asked, rest): (Vec<_>, Vec<_>) =
            std::mem::take(&mut s.stats_wanted)
                .into_iter()
                .partition(|n| !n.is_empty());
        s.stats_wanted = rest;
        asked
    })
}

/// The moderators view wants fresh numbers (at most once a minute)
pub fn want_peer_stats() {
    let t = now();
    with(|s| {
        if t >= s.stats_asked + 60 {
            s.stats_asked = t;
            s.stats_wanted.push(String::new());
        }
    });
}

/// True once if the moderators view asked for peer stats
pub fn take_stats_ask() -> bool {
    with(|s| {
        let had = s.stats_wanted.iter().any(String::is_empty);
        s.stats_wanted.retain(|n| !n.is_empty());
        had
    })
}

pub fn moderators() -> Vec<(String, Stats)> {
    with(|s| {
        let mut v: Vec<(String, Stats)> = s.peers.values().cloned().collect();
        v.sort_by_key(|(n, _)| n.to_lowercase());
        v
    })
}

/// Counts of (warns, kicks, bans, flags) in the lines of a panel action
pub fn classify(
    original: &[String],
    converted: &[String],
) -> (u32, u32, u32, u32) {
    let (mut warns, mut kicks, mut bans) = (0, 0, 0);
    for line in original {
        let lower = line.trim().to_lowercase();
        if lower.starts_with("/delay") {
            continue;
        }
        if lower.starts_with("/mode") {
            if lower.split_whitespace().nth(2) == Some("+b") {
                bans += 1;
            }
            continue;
        }
        if lower.contains("chanserv :kick") {
            kicks += 1;
        } else if lower.contains("chanserv") {
            continue;
        } else if lower.starts_with("/msg")
            || lower.starts_with("/notice")
            || lower.starts_with("/raw privmsg")
            || lower.starts_with("/me")
            || !lower.starts_with('/')
        {
            warns += 1;
        }
    }
    let flags = converted
        .iter()
        .filter(|l| l.to_lowercase().contains("chanserv :flags"))
        .count() as u32;
    (warns, kicks, bans, flags)
}

/// Pull a trailing `/delay N` + `/mode C -b mask` out of panel lines (the
/// unban is then done by the persistent table). Returns the remaining lines
/// and the (channel, mask, seconds) to register.
pub fn extract_timed(
    lines: Vec<String>,
) -> (Vec<String>, Option<(String, String, u64)>) {
    let n = lines.len();
    if n >= 3 {
        let secs = lines[n - 2]
            .trim()
            .strip_prefix("/delay ")
            .and_then(|v| v.trim().parse::<u64>().ok());
        let last: Vec<&str> = lines[n - 1].split_whitespace().collect();
        if let Some(secs) = secs
            && secs > 0
            && last.len() == 4
            && last[0].eq_ignore_ascii_case("/mode")
            && last[2] == "-b"
        {
            let (channel, mask) = (last[1].to_string(), last[3].to_string());
            let has_ban = lines[..n - 2].iter().any(|l| {
                let p: Vec<&str> = l.split_whitespace().collect();
                p.len() == 4
                    && p[0].eq_ignore_ascii_case("/mode")
                    && p[1] == channel
                    && p[2] == "+b"
                    && p[3] == mask
            });
            if has_ban && ok_channel(&channel) && ok_mask(&mask) {
                let mut rest = lines;
                rest.truncate(n - 2);
                return (rest, Some((channel, mask, secs)));
            }
        }
    }
    (lines, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn parses_commands() {
        assert_eq!(
            parse("CLAIM #norge Ola"),
            Some(Msg::Claim { channel: "#norge".into(), nick: "Ola".into() })
        );
        assert_eq!(
            parse("BAN ab-1 #norge *!a@b.c 1700000000 Kari"),
            Some(Msg::Ban {
                id: "ab-1".into(),
                channel: "#norge".into(),
                mask: "*!a@b.c".into(),
                expires: 1_700_000_000,
                owner: "Kari".into()
            })
        );
        assert_eq!(parse("STATS?"), Some(Msg::StatsReq));
        match parse("STATS warns=1 kicks=2 bans=3 flags=4 since=2026-01-02") {
            Some(Msg::Stats(s)) => {
                assert_eq!((s.warns, s.kicks, s.bans, s.flags), (1, 2, 3, 4));
                assert_eq!(s.since, "2026-01-02");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn rejects_bad_fields() {
        assert_eq!(parse("CLAIM norge Ola"), None);
        assert_eq!(parse("CLAIM #norge"), None);
        assert_eq!(parse("BAN id #c mask notnum Kari"), None);
        assert_eq!(parse("UNBAN bad!id Kari"), None);
        let long = "x".repeat(200);
        assert_eq!(parse(&format!("CLAIM #c {long}")), None);
        assert_eq!(parse("STATS warns=x"), None);
        assert_eq!(parse("HELLO"), None);
    }

    #[test]
    fn sender_permission() {
        assert!(sender_allowed(true, false));
        assert!(sender_allowed(false, true));
        assert!(!sender_allowed(false, false));
    }

    #[test]
    fn ranking_excludes_owner_and_folds_case() {
        let r = ranking("kari", &v(&["Per", "KARI", "anne", "Per", "Bjorn"]));
        assert_eq!(r, v(&["anne", "bjorn", "per"]));
    }

    #[test]
    fn takeover_timing() {
        assert_eq!(takeover_delay(0), 60);
        assert_eq!(takeover_delay(2), 120);
        assert!(!takeover_due(1059, 1000, 0));
        assert!(takeover_due(1060, 1000, 0));
        assert!(!takeover_due(1089, 1000, 1));
        assert!(takeover_due(1090, 1000, 1));
    }

    #[test]
    fn extracts_timed_ban() {
        let lines = v(&[
            "/mode #n +b *!a@b",
            "/raw PRIVMSG ChanServ :KICK #n Ola x",
            "/delay 600",
            "/mode #n -b *!a@b",
        ]);
        let (rest, timed) = extract_timed(lines);
        assert_eq!(rest.len(), 2);
        assert_eq!(timed, Some(("#n".into(), "*!a@b".into(), 600)));
        let (rest, timed) =
            extract_timed(v(&["/mode #n +b *!a@b", "/delay 5"]));
        assert_eq!(rest.len(), 2);
        assert!(timed.is_none());
    }

    fn has(server: &str, id: &str) -> bool {
        active_bans().iter().any(|b| b.id == id && b.server == server)
    }

    #[test]
    fn shared_ban_needs_op_owner_and_a_future_expiry() {
        let server = "testnet-handle";
        let t = now();
        let line = format!("BAN zz1 #t *!x@y {} Kari", t + 600);
        let q = Via::Query;
        // not op in the channel
        assert!(handle(server, "Kari", &line, q, true, |_| false));
        assert!(!has(server, "zz1"));
        // the owner must be the sender
        handle(server, "Mallory", &line, q, true, |_| true);
        assert!(!has(server, "zz1"));
        // never from a CTCP reply
        handle(server, "Kari", &line, Via::Reply, true, |_| true);
        assert!(!has(server, "zz1"));
        // already expired: would make everyone unban at once
        let past = format!("BAN zz0 #t *!x@y {} Kari", t - 100);
        handle(server, "Kari", &past, q, true, |_| true);
        assert!(!has(server, "zz0"));
        handle(server, "Kari", &line, q, true, |_| true);
        assert!(has(server, "zz1"));
    }

    #[test]
    fn unban_messages_never_end_a_ban() {
        let server = "testnet-unban";
        let t = now();
        let line = format!("BAN zz3 #u *!x@y {} Kari", t + 600);
        handle(server, "Kari", &line, Via::Query, true, |_| true);
        // another op claiming it was lifted does not cancel the unban timer
        handle(server, "Per", "UNBAN zz3 Per", Via::Query, true, |_| true);
        handle(server, "Per", "TAKEOVER zz3 Per", Via::Query, true, |_| true);
        assert!(has(server, "zz3"));
        // only the MODE -b seen in the channel does
        observe_mode(server, "#U", Some("Per"), false, "*!X@Y");
        assert!(!has(server, "zz3"));
    }

    #[test]
    fn takeover_only_for_bans_seen_set_by_the_owner() {
        let server = "testnet-due";
        let t = now();
        let elig = |_: &str| v(&["Kari", "Anne", "Per"]);
        // Kari announces a ban that nobody saw being set
        handle(
            server,
            "Kari",
            &format!("BAN zz2 #d *!x@y {} Kari", t + 60),
            Via::Query,
            true,
            |_| true,
        );
        // Anne is rank 0: due 60 s after expiry, but the ban is not verified
        assert!(due(server, "Anne", t + 200, elig).is_empty());
        // set by someone else: still not verified
        observe_mode(server, "#d", Some("Mallory"), true, "*!x@y");
        assert!(due(server, "Anne", t + 200, elig).is_empty());
        // seen set by the owner: now Anne takes over, Per (rank 1) waits
        observe_mode(server, "#d", Some("Kari"), true, "*!x@y");
        assert!(due(server, "Per", t + 125, elig).is_empty());
        assert_eq!(due(server, "Anne", t + 125, elig).len(), 1);
    }

    #[test]
    fn only_the_owner_verifies_and_earlier_sightings_count() {
        let server = "testnet-seen";
        let t = now();
        observe_mode(server, "#s", Some("Kari"), true, "*!a@b");
        observe_mode(server, "#s2", Some("ChanServ"), true, "*!a@b");
        handle(
            server,
            "Kari",
            &format!("BAN zz4 #s *!a@b {} Kari", t + 60),
            Via::Query,
            true,
            |_| true,
        );
        assert!(active_bans().iter().any(|b| b.id == "zz4" && b.verified));
        // a ban set by ChanServ is not the owner's: never verified
        handle(
            server,
            "Kari",
            &format!("BAN zz5 #s2 *!a@b {} Kari", t + 60),
            Via::Query,
            true,
            |_| true,
        );
        assert!(active_bans().iter().any(|b| b.id == "zz5" && !b.verified));
    }

    #[test]
    fn unban_stays_until_the_minus_b_is_seen() {
        let server = "testnet-retry";
        let t = now();
        register_ban(server, "#r", "*!r@r", t + 5, "Me");
        let elig = |_: &str| v(&["Me"]);
        let ban = || active_bans().into_iter().find(|b| b.server == server);
        let late = t + 10;
        assert_eq!(due(server, "Me", late, elig).len(), 1);
        // still listed, and not resent before the retry time
        assert!(ban().is_some());
        assert!(due(server, "Me", late + 1, elig).is_empty());
        // retried until the limit, then reported as failed
        assert_eq!(due(server, "Me", late + RETRY_SECS, elig).len(), 1);
        assert_eq!(due(server, "Me", late + 2 * RETRY_SECS, elig).len(), 1);
        assert!(due(server, "Me", late + 3 * RETRY_SECS, elig).is_empty());
        assert!(ban().is_some_and(|b| b.failed));
        // the seen -b removes it
        observe_mode(server, "#r", Some("Me"), false, "*!r@r");
        assert!(ban().is_none());
    }

    #[test]
    fn json_is_written_through_a_temp_file() {
        let dir = std::env::temp_dir().join(format!("woggle-json-{}", now()));
        let path = dir.join("bans.json");
        write_atomic(&path, "[1]").unwrap();
        write_atomic(&path, "[2]").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "[2]");
        assert!(!path.with_extension("json.tmp").exists());
        assert_eq!(read_json::<Vec<u8>>(&path), Some(vec![2]));
        std::fs::write(&path, "{broken").unwrap();
        assert_eq!(read_json::<Vec<u8>>(&path), None);
        assert!(path.with_extension("json.bad").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stats_only_between_ops() {
        let server = "testnet-stats";
        let q = Via::Query;
        // a non-op asking gets nothing
        handle(server, "Nosy", "STATS?", q, false, |_| false);
        // asking through a CTCP reply gets nothing either
        handle(server, "Nosy2", "STATS?", Via::Reply, true, |_| true);
        assert!(!take_stats_requests().iter().any(|n| n.starts_with("Nosy")));
        handle(server, "OpAnne", "STATS?", q, true, |_| false);
        assert!(take_stats_requests().contains(&"OpAnne".to_string()));

        let reply = "STATS warns=9 kicks=9 bans=9 flags=9 since=2026-01-01";
        // unsolicited or from a non-op: not listed
        handle(server, "Fake", reply, Via::Query, true, |_| true);
        handle(server, "Fake2", reply, Via::Reply, false, |_| false);
        assert!(!moderators().iter().any(|(n, _)| n.starts_with("Fake")));
        want_peer_stats();
        let _ = take_stats_ask();
        handle(server, "OpPer", reply, Via::Reply, true, |_| false);
        assert!(moderators().iter().any(|(n, _)| n == "OpPer"));
    }
}
