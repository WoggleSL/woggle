//! Self-update for Woggle: public GitHub release API over HTTPS, checked
//! against the release's `SHA256SUMS`.
use std::path::{Path, PathBuf};
use std::process::Command;

pub const VERSION: &str = match option_env!("WOGGLE_VERSION") {
    Some(version) => version,
    None => "dev",
};
/// Set on the copy started after an update so it waits for the old lock
pub const RESTART_ENV: &str = "WOGGLE_RESTARTED";
pub const REPO: &str = "WoggleSL/woggle";
pub const RELEASES_URL: &str = "https://github.com/WoggleSL/woggle/releases";
pub const DOCS_URL: &str = "https://wogglesl.github.io/wiki/";

/// Release file for this platform. macOS ships a disk image the updater
/// cannot install, so it only offers the release page there.
#[cfg(windows)]
const ASSET: Option<&str> = Some("woggle-windows-x86_64.zip");
#[cfg(all(not(windows), not(target_os = "macos")))]
const ASSET: Option<&str> = Some("woggle-linux-x86_64.tar.gz");
#[cfg(target_os = "macos")]
const ASSET: Option<&str> = None;

/// Whether this build can install an update by itself
pub fn can_install() -> bool {
    ASSET.is_some()
}

static INSTALLING: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

struct InstallGuard;

impl InstallGuard {
    fn acquire() -> Option<Self> {
        use std::sync::atomic::Ordering;
        INSTALLING
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .ok()
            .map(|_| Self)
    }
}

impl Drop for InstallGuard {
    fn drop(&mut self) {
        INSTALLING.store(false, std::sync::atomic::Ordering::Release);
    }
}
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
    Failed(String),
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

const API: &str = "https://api.github.com/repos/WoggleSL/woggle/releases";
const SUMS_ASSET: &str = "SHA256SUMS";
const MAX_DOWNLOAD: u64 = 300 * 1024 * 1024;

fn client() -> Result<reqwest::Client, String> {
    crate::config::proxy::build_client(None, None).map_err(|e| e.to_string())
}

async fn get_json(
    client: &reqwest::Client,
    url: &str,
) -> Result<serde_json::Value, String> {
    client
        .get(url)
        .header(reqwest::header::USER_AGENT, "woggle")
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())
}

pub async fn check() -> Result<Release, CheckError> {
    let result = async {
        let json = get_json(&client()?, &format!("{API}/latest")).await?;
        let field = |name: &str| {
            json.get(name)
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string()
        };
        let tag = field("tag_name");
        if tag.is_empty() {
            return Err("no releases found".to_string());
        }
        Ok(Release {
            tag,
            published: field("published_at").chars().take(10).collect(),
        })
    }
    .await
    .map_err(CheckError::Failed);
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

fn asset_url(release: &serde_json::Value, name: &str) -> Option<String> {
    release
        .get("assets")?
        .as_array()?
        .iter()
        .find(|a| a.get("name").and_then(|n| n.as_str()) == Some(name))?
        .get("browser_download_url")?
        .as_str()
        .filter(|u| u.starts_with("https://"))
        .map(str::to_string)
}

async fn download(
    client: &reqwest::Client,
    url: &str,
) -> Result<Vec<u8>, String> {
    let mut response = client
        .get(url)
        .header(reqwest::header::USER_AGENT, "woggle")
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())?
    {
        if bytes.len() as u64 + chunk.len() as u64 > MAX_DOWNLOAD {
            return Err("the download is too large".to_string());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

/// The hash listed for `name` in a `sha256sum` style file.
fn expected_hash(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (hash, file) = line.split_once(char::is_whitespace)?;
        let file = file.trim().trim_start_matches('*');
        (file == name).then(|| hash.to_ascii_lowercase())
    })
}

fn verify(archive: &[u8], sums: &str, name: &str) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    let expected = expected_hash(sums, name)
        .ok_or_else(|| format!("{SUMS_ASSET} has no entry for {name}"))?;
    let actual = hex::encode(Sha256::digest(archive));
    if actual == expected {
        Ok(())
    } else {
        Err("checksum mismatch, the download was not installed".to_string())
    }
}

fn tar_path() -> PathBuf {
    #[cfg(windows)]
    {
        let root = std::env::var_os("SystemRoot")
            .unwrap_or_else(|| "C:\\Windows".into());
        PathBuf::from(root).join("System32").join("tar.exe")
    }
    #[cfg(not(windows))]
    {
        let usr = PathBuf::from("/usr/bin/tar");
        if usr.exists() {
            usr
        } else {
            PathBuf::from("/bin/tar")
        }
    }
}

pub async fn install(tag: String) -> Result<PathBuf, String> {
    let asset = ASSET.ok_or_else(|| {
        "updating in place is not available on this system".to_string()
    })?;
    let _guard = InstallGuard::acquire()
        .ok_or_else(|| "an update is already being installed".to_string())?;
    if tag.is_empty()
        || !tag
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        return Err("invalid release tag".to_string());
    }
    let target = target_exe()?;
    let client = client()?;
    let release = get_json(&client, &format!("{API}/tags/{tag}")).await?;
    let archive_url = asset_url(&release, asset)
        .ok_or_else(|| format!("{asset} is not part of {tag}"))?;
    let sums_url = asset_url(&release, SUMS_ASSET).ok_or_else(|| {
        format!("{SUMS_ASSET} is missing from {tag}, not installing")
    })?;

    let archive = download(&client, &archive_url).await?;
    let sums = String::from_utf8_lossy(&download(&client, &sums_url).await?)
        .into_owned();
    verify(&archive, &sums, asset)?;

    tokio::task::spawn_blocking(move || install_archive(&archive, asset, &target))
        .await
        .unwrap_or_else(|e| Err(e.to_string()))
}

fn install_archive(
    archive: &[u8],
    asset: &str,
    target: &Path,
) -> Result<PathBuf, String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let archive_path = dir.path().join(asset);
    std::fs::write(&archive_path, archive).map_err(|e| e.to_string())?;
    let out = dir.path().join("out");
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;

    let status = Command::new(tar_path())
        .arg(if cfg!(windows) { "-xf" } else { "-xzf" })
        .arg(&archive_path)
        .arg("-C")
        .arg(&out)
        .status()
        .map_err(|e| format!("tar: {e}"))?;
    if !status.success() {
        return Err("could not extract the download".to_string());
    }

    let new = find_binary(&out)
        .ok_or_else(|| format!("{BINARY} not found in the download"))?;

    let staged = target.with_extension("new");
    if let Err(error) = swap_in(&new, &staged, target) {
        let _ = std::fs::remove_file(&staged);
        return Err(error);
    }

    Ok(target.to_path_buf())
}

fn swap_in(new: &Path, staged: &Path, target: &Path) -> Result<(), String> {
    std::fs::copy(new, staged).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(
            staged,
            std::fs::Permissions::from_mode(0o755),
        );
    }

    #[cfg(windows)]
    {
        let old = target.with_extension("old");
        let _ = std::fs::remove_file(&old);
        std::fs::rename(target, &old).map_err(|e| e.to_string())?;
        if let Err(e) = std::fs::rename(staged, target) {
            return match std::fs::rename(&old, target) {
                Ok(()) => Err(e.to_string()),
                Err(restore) => Err(format!(
                    "{e}; could not put the old version back ({restore}), it is saved as {}",
                    old.display()
                )),
            };
        }
    }
    #[cfg(not(windows))]
    std::fs::rename(staged, target).map_err(|e| e.to_string())?;

    Ok(())
}

/// Remove the previous exe that Windows keeps after an update
pub fn cleanup_old() {
    #[cfg(windows)]
    if let Ok(target) = target_exe() {
        let _ = std::fs::remove_file(target.with_extension("old"));
    }
}

/// Start a fresh copy of Woggle (the caller exits afterwards)
pub fn relaunch(exe: &Path) -> Result<(), String> {
    let exe = exe
        .to_string_lossy()
        .trim_end_matches(" (deleted)")
        .to_string();
    Command::new(exe)
        .args(std::env::args().skip(1))
        .env(RESTART_ENV, "1")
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

#[cfg(test)]
mod tests {
    use super::*;

    const NAME: &str = "woggle-linux-x86_64.tar.gz";
    // sha256("abc")
    const ABC: &str =
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn accepts_matching_hash() {
        let sums = format!("{ABC}  {NAME}\n");
        assert!(verify(b"abc", &sums, NAME).is_ok());
        let sums = format!("{}  *{NAME}\n", ABC.to_uppercase());
        assert!(verify(b"abc", &sums, NAME).is_ok());
    }

    #[test]
    fn refuses_mismatch_and_missing_entry() {
        let sums = format!("{ABC}  {NAME}\n");
        assert!(verify(b"abd", &sums, NAME).is_err());
        assert!(verify(b"abc", &sums, "other.zip").is_err());
        assert!(verify(b"abc", "", NAME).is_err());
    }

    #[test]
    fn asset_is_one_the_workflow_uploads() {
        let workflow =
            include_str!("../../.github/workflows/scoutlink-build.yml");
        if let Some(asset) = ASSET {
            let stem = asset
                .trim_end_matches(".tar.gz")
                .trim_end_matches(".zip")
                .trim_start_matches("woggle-");
            assert!(workflow.contains(&format!("name: {stem}")), "{asset}");
        }
    }
}
