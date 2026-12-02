//! Self-update for Woggle through the GitHub CLI (`gh`).
use std::path::{Path, PathBuf};
use std::process::Command;

pub const VERSION: &str = match option_env!("WOGGLE_VERSION") {
    Some(version) => version,
    None => "dev",
};
pub const REPO: &str = "WoggleSL/woggle";
pub const RELEASES_URL: &str = "https://github.com/WoggleSL/woggle/releases";
pub const DOCS_URL: &str = "https://wogglesl.github.io/wiki/";

#[cfg(windows)]
const ASSET: &str = "woggle-windows-x86_64.zip";
#[cfg(not(windows))]
const ASSET: &str = "woggle-linux-x86_64.tar.gz";
#[cfg(windows)]
const BINARY: &str = "woggle.exe";
#[cfg(not(windows))]
const BINARY: &str = "woggle";

/// "vX" for releases, "dev" for local builds
pub fn tagged_version() -> String {
    if VERSION == "dev" || VERSION.starts_with('v') {
        VERSION.to_string()
    } else {
        format!("v{VERSION}")
    }
}

#[derive(Debug, Clone)]
pub struct Release {
    pub tag: String,
    pub published: String,
}

#[derive(Debug, Clone)]
pub enum CheckError {
    /// `gh` is not installed
    GhMissing,
    /// `gh` failed, most likely not logged in
    GhFailed(String),
}

impl Release {
    pub fn is_newer(&self) -> bool {
        let current = VERSION.trim_start_matches('v');
        let latest = self.tag.trim_start_matches('v');
        if current == "dev" {
            return true;
        }
        version_compare::compare_to(current, latest, version_compare::Cmp::Lt)
            .unwrap_or(current != latest)
    }
}

fn gh(args: &[&str], dir: Option<&Path>) -> Result<String, CheckError> {
    let mut command = Command::new("gh");
    command.args(args);
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    let output = command.output().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            CheckError::GhMissing
        } else {
            CheckError::GhFailed(e.to_string())
        }
    })?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(CheckError::GhFailed(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ))
    }
}

pub fn check_blocking() -> Result<Release, CheckError> {
    let out = gh(
        &[
            "release",
            "list",
            "-R",
            REPO,
            "--exclude-drafts",
            "--limit",
            "1",
            "--json",
            "tagName,publishedAt",
        ],
        None,
    )?;
    let json: serde_json::Value = serde_json::from_str(&out)
        .map_err(|e| CheckError::GhFailed(e.to_string()))?;
    let first = json
        .get(0)
        .ok_or_else(|| CheckError::GhFailed("no releases found".into()))?;
    let field = |name: &str| {
        first
            .get(name)
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string()
    };
    Ok(Release {
        tag: field("tagName"),
        published: field("publishedAt").chars().take(10).collect(),
    })
}

pub async fn check() -> Result<Release, CheckError> {
    let result = tokio::task::spawn_blocking(check_blocking)
        .await
        .unwrap_or_else(|e| Err(CheckError::GhFailed(e.to_string())));
    match &result {
        Ok(release) => log::info!(
            target: "woggle",
            "Oppdateringssjekk: {} tilgjengelig",
            release.tag
        ),
        Err(_) => log::info!(target: "woggle", "Oppdateringssjekk: feilet"),
    }
    result
}

pub async fn install(tag: String) -> Result<PathBuf, String> {
    tokio::task::spawn_blocking(move || install_blocking(&tag))
        .await
        .unwrap_or_else(|e| Err(e.to_string()))
}

fn find_binary(dir: &Path) -> Option<PathBuf> {
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_binary(&path) {
                return Some(found);
            }
        } else if path.file_name().is_some_and(|n| n == BINARY) {
            return Some(path);
        }
    }
    None
}

/// Path that gets replaced (overridable for testing)
pub fn target_exe() -> Result<PathBuf, String> {
    if let Ok(path) = std::env::var("WOGGLE_UPDATE_EXE") {
        return Ok(PathBuf::from(path));
    }
    std::env::current_exe().map_err(|e| e.to_string())
}

fn install_blocking(tag: &str) -> Result<PathBuf, String> {
    let target = target_exe()?;
    let dir = std::env::temp_dir()
        .join(format!("woggle-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    let result = (|| {
        gh(
            &[
                "release",
                "download",
                tag,
                "-R",
                REPO,
                "--pattern",
                ASSET,
                "--clobber",
            ],
            Some(&dir),
        )
        .map_err(|e| match e {
            CheckError::GhMissing => "gh is not installed".to_string(),
            CheckError::GhFailed(s) => s,
        })?;

        let status = Command::new("tar")
            .arg(if cfg!(windows) { "-xf" } else { "-xzf" })
            .arg(ASSET)
            .current_dir(&dir)
            .status()
            .map_err(|e| format!("tar: {e}"))?;
        if !status.success() {
            return Err("could not extract the download".to_string());
        }

        let new = find_binary(&dir)
            .ok_or_else(|| format!("{BINARY} not found in the download"))?;

        let staged = target.with_extension("new");
        std::fs::copy(&new, &staged).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(
                &staged,
                std::fs::Permissions::from_mode(0o755),
            );
        }

        #[cfg(windows)]
        {
            let old = target.with_extension("old");
            let _ = std::fs::remove_file(&old);
            std::fs::rename(&target, &old).map_err(|e| e.to_string())?;
            if let Err(e) = std::fs::rename(&staged, &target) {
                let _ = std::fs::rename(&old, &target);
                return Err(e.to_string());
            }
        }
        #[cfg(not(windows))]
        std::fs::rename(&staged, &target).map_err(|e| e.to_string())?;

        Ok(target.clone())
    })();

    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// Start a fresh copy of Woggle (the caller exits afterwards)
pub fn relaunch(exe: &Path) -> Result<(), String> {
    let exe = exe
        .to_string_lossy()
        .trim_end_matches(" (deleted)")
        .to_string();
    Command::new(exe)
        .args(std::env::args().skip(1))
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Texts in no / da / sv / en
pub fn tr(lang: &str, key: &str) -> &'static str {
    let i = match lang {
        "da" => 1,
        "sv" => 2,
        "en" => 3,
        _ => 0,
    };
    let row: [&'static str; 4] = match key {
        "title" => ["Oppdatering", "Opdatering", "Uppdatering", "Update"],
        "current" => ["Nåværende versjon", "Nuværende version", "Nuvarande version", "Current version"],
        "latest" => ["Siste versjon", "Seneste version", "Senaste version", "Latest version"],
        "released" => ["Utgitt", "Udgivet", "Utgiven", "Released"],
        "checking" => ["Sjekker etter oppdateringer…", "Søger efter opdateringer…", "Söker efter uppdateringar…", "Checking for updates…"],
        "up_to_date" => ["Du har den nyeste versjonen.", "Du har den nyeste version.", "Du har den senaste versionen.", "You are up to date."],
        "available" => ["En ny versjon er tilgjengelig.", "En ny version er tilgængelig.", "En ny version finns.", "A new version is available."],
        "update_now" => ["Oppdater nå", "Opdater nu", "Uppdatera nu", "Update now"],
        "open_release" => ["Åpne utgivelsessiden", "Åbn udgivelsessiden", "Öppna utgivningssidan", "Open release page"],
        "close" => ["Lukk", "Luk", "Stäng", "Close"],
        "downloading" => ["Laster ned og installerer…", "Downloader og installerer…", "Laddar ner och installerar…", "Downloading and installing…"],
        "installed" => ["Oppdateringen er installert.", "Opdateringen er installeret.", "Uppdateringen är installerad.", "The update is installed."],
        "restart" => ["Start Woggle på nytt", "Genstart Woggle", "Starta om Woggle", "Restart Woggle"],
        "gh_missing" => ["Installer GitHub CLI (gh) og logg inn:", "Installer GitHub CLI (gh) og log ind:", "Installera GitHub CLI (gh) och logga in:", "Install the GitHub CLI (gh) and log in:"],
        "gh_login" => ["Logg inn på gh med:", "Log ind på gh med:", "Logga in på gh med:", "Log in to gh with:"],
        "error" => ["Feil", "Fejl", "Fel", "Error"],
        "settings" => ["Woggle: Innstillinger", "Woggle: Indstillinger", "Woggle: Inställningar", "Woggle: Settings"],
        "mods" => ["Woggle: Moderasjon", "Woggle: Moderation", "Woggle: Moderering", "Woggle: Moderation"],
        "woglog" => ["Woggle: Woglog", "Woggle: Woglog", "Woggle: Woglog", "Woggle: Woglog"],
        "logs" => ["Woggle: Chatlogger", "Woggle: Chatlogs", "Woggle: Chattloggar", "Woggle: Chat logs"],
        "check" => ["Woggle: Se etter oppdateringer", "Woggle: Søg efter opdateringer", "Woggle: Sök efter uppdateringar", "Woggle: Check for updates"],
        "modes" => ["Woggle: Kanalmodus", "Woggle: Kanaltilstand", "Woggle: Kanalläge", "Woggle: Channel modes"],
        "about" => ["Woggle: Om Woggle", "Woggle: Om Woggle", "Woggle: Om Woggle", "Woggle: About Woggle"],
        "docs" => ["Woggle: Dokumentasjon", "Woggle: Dokumentation", "Woggle: Dokumentation", "Woggle: Docs"],
        _ => ["", "", "", ""],
    };
    row[i]
}

/// Raw `MODE <params>` message
pub fn mode_command(params: Vec<String>) -> crate::message::Encoded {
    if params.len() > 1 {
        log::info!(target: "woggle", "Kanalmodus sendt: MODE {}", params.join(" "));
    }
    irc::proto::command("MODE", params).into()
}

/// `MODE #channel`, asking for the current modes
pub fn mode_request(channel: &crate::target::Channel) -> crate::message::Encoded {
    mode_command(vec![channel.to_string()])
}

/// Channel mode letters from ISUPPORT CHANMODES, None if not advertised
pub fn advertised_chanmodes(
    isupport: &hashbrown::HashMap<crate::isupport::Kind, crate::isupport::Parameter>,
) -> Option<String> {
    match isupport.get(&crate::isupport::Kind::CHANMODES)? {
        crate::isupport::Parameter::CHANMODES(kinds) => {
            Some(kinds.iter().flat_map(|k| k.modes.chars()).collect())
        }
        _ => None,
    }
}
