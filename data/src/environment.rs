use std::path::{Path, PathBuf};
use std::{env, fs, io};

pub const VERSION: &str = env!("VERSION");
pub const GIT_HASH: Option<&str> = option_env!("GIT_HASH");
pub const CONFIG_FILE_NAME: &str = "config.toml";
pub const APPLICATION_ID: &str = "io.github.WoggleSL.Woggle";
pub const WIKI_WEBSITE: &str = "https://github.com/WoggleSL/woggle/wiki";
pub const THEME_WEBSITE: &str = "https://themes.halloy.chat";
pub const CONTACT: &str = "https://github.com/WoggleSL/woggle/issues";
pub const RELEASE_WEBSITE: &str =
    "https://github.com/WoggleSL/woggle/releases/latest";
pub const SOURCE_WEBSITE: &str = "https://github.com/WoggleSL/woggle";

pub fn formatted_version() -> String {
    let hash = GIT_HASH
        .map(|hash| format!(" ({hash})"))
        .unwrap_or_default();

    format!("{VERSION}{hash}")
}

/// Folder name for Woggle's config, data and cache.
pub const DIR_NAME: &str = "woggle";
/// Folder name Woggle shared with Halloy before it got its own.
const LEGACY_DIR_NAME: &str = "halloy";
/// Written into a Woggle folder once the old folder was copied (or there was
/// nothing to copy), so the copy only ever happens once.
/// Marker written by earlier versions, one per destination folder
const LEGACY_MIGRATED_MARKER: &str = ".migrated-from-halloy";

pub fn config_dir() -> PathBuf {
    portable_dir().unwrap_or_else(|| platform_specific_config_dir(DIR_NAME))
}

pub fn data_dir() -> PathBuf {
    portable_dir().unwrap_or_else(|| platform_specific_data_dir(DIR_NAME))
}

pub fn cache_dir() -> PathBuf {
    platform_specific_cache_dir(DIR_NAME)
}

/// Checks if a portable dir is explicitly set or if a config file
/// exists in the same directory as the executable.
/// If so, it'll use that directory for both config & data dirs.
fn portable_dir() -> Option<PathBuf> {
    if let Some(path) =
        env::var_os("WOGGLE_PORTABLE_DIR").or_else(|| env::var_os("HALLOY_PORTABLE_DIR"))
    {
        let path = PathBuf::from(path);
        if path.is_dir() {
            return Some(path);
        } else {
            panic!("Given portable directory isn't valid!");
        }
    }

    let exe = env::current_exe().ok()?;
    let dir = exe.parent()?;

    dir.join(CONFIG_FILE_NAME)
        .is_file()
        .then(|| dir.to_path_buf())
}

fn platform_specific_config_dir(name: &str) -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        // Priority order for config directory on macOS:
        // 1. XDG config dir (~/.config/<name>)
        // 2. User config directory (~/Library/Application Support/<name>)
        xdg_config_dir(name).unwrap_or_else(|| {
            dirs_next::config_dir()
                .expect("expected valid config dir")
                .join(name)
        })
    }
    #[cfg(not(target_os = "macos"))]
    {
        dirs_next::config_dir()
            .expect("expected valid config dir")
            .join(name)
    }
}

#[cfg(target_os = "macos")]
fn xdg_config_dir(name: &str) -> Option<PathBuf> {
    let config_path = xdg::BaseDirectories::new().config_home?;
    let config_dir = config_path.join(name);

    // if the config file exists, use the xdg config dir
    config_dir
        .join(CONFIG_FILE_NAME)
        .is_file()
        .then_some(config_dir)
}

fn platform_specific_data_dir(name: &str) -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        // Priority order for data directory on macOS:
        // 1. XDG data dir (~/.local/share/<name>)
        // 2. User data directory (~/Library/Application Support/<name>)
        xdg_data_dir(name).unwrap_or_else(|| {
            dirs_next::data_dir()
                .expect("expected valid data dir")
                .join(name)
        })
    }
    #[cfg(not(target_os = "macos"))]
    {
        dirs_next::data_dir()
            .expect("expected valid data dir")
            .join(name)
    }
}

#[cfg(target_os = "macos")]
fn xdg_data_dir(name: &str) -> Option<PathBuf> {
    let data_path = xdg::BaseDirectories::new().data_home?;
    let data_dir = data_path.join(name);

    // if the history directory exists, use the xdg data dir
    data_dir.join("history").is_dir().then_some(data_dir)
}

fn platform_specific_cache_dir(name: &str) -> PathBuf {
    dirs_next::cache_dir()
        .expect("expected valid cache dir")
        .join(name)
}

/// Copies the old `halloy` config, data and cache folders into the `woggle`
/// folders, once. Files that already exist in the Woggle folders are kept, so
/// a config written by an installer before the first start is not replaced.
/// The old folders are left as they are, for Halloy or for going back.
///
/// Returns one line per folder for the log, which isn't set up yet when this
/// runs.
pub fn migrate_legacy_dirs() -> Vec<String> {
    if portable_dir().is_some() {
        return vec![];
    }

    let pairs = [
        (
            platform_specific_config_dir(LEGACY_DIR_NAME),
            platform_specific_config_dir(DIR_NAME),
        ),
        (
            platform_specific_data_dir(LEGACY_DIR_NAME),
            platform_specific_data_dir(DIR_NAME),
        ),
        (
            platform_specific_cache_dir(LEGACY_DIR_NAME),
            platform_specific_cache_dir(DIR_NAME),
        ),
    ];

    pairs
        .iter()
        .filter_map(|(old, new)| {
            migrate_dir(old, new).or_else(|| {
                Some(format!(
                    "skipped {old:?}: already migrated into {new:?}"
                ))
            })
        })
        .collect()
}

/// One marker per source folder, so two sources sharing a destination (config
/// and data on macOS) are each migrated.
fn marker_name(old: &Path) -> String {
    let source: String = old
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    format!(".migrated-from-{source}")
}

fn already_migrated(old: &Path, new: &Path) -> bool {
    if new.join(marker_name(old)).exists() {
        return true;
    }
    // Earlier versions wrote a single marker holding the source path
    fs::read_to_string(new.join(LEGACY_MIGRATED_MARKER))
        .is_ok_and(|from| Path::new(from.trim()) == old)
}

fn migrate_dir(old: &Path, new: &Path) -> Option<String> {
    if old == new || already_migrated(old, new) {
        return None;
    }

    let report = if old.is_dir() {
        match copy_missing(old, new) {
            Ok(copied) => format!("copied {copied} files from {old:?} to {new:?}"),
            Err(error) => {
                // Leave no marker, so the next start tries again.
                return Some(format!(
                    "could not copy {old:?} to {new:?}: {error}"
                ));
            }
        }
    } else {
        format!("nothing to copy into {new:?}")
    };

    let _ = fs::create_dir_all(new);
    let _ = fs::write(new.join(marker_name(old)), format!("{}\n", old.display()));

    Some(report)
}

/// Copies every file under `from` into `to` that doesn't exist there yet.
/// Lock files and the old IPC address are skipped. Returns how many files were copied.
fn copy_missing(from: &Path, to: &Path) -> io::Result<usize> {
    let mut copied = 0;

    for entry in walkdir::WalkDir::new(from).follow_links(false) {
        let entry = entry.map_err(io::Error::other)?;
        let Ok(relative) = entry.path().strip_prefix(from) else {
            continue;
        };
        let target = to.join(relative);

        if entry.file_type().is_dir() {
            fs::create_dir_all(&target)?;
        } else if entry.file_type().is_file()
            && entry.path().extension().is_none_or(|ext| ext != "lock")
            && entry.file_name() != "ipc.txt"
            && !target.exists()
        {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(entry.path(), &target)?;
            copied += 1;
        }
    }

    Ok(copied)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_only_missing_files_and_only_once() {
        let root = tempfile::tempdir().unwrap();
        let old = root.path().join("halloy");
        let new = root.path().join("woggle");

        fs::create_dir_all(old.join("history")).unwrap();
        fs::write(old.join("config.toml"), "old config").unwrap();
        fs::write(old.join("woggle_bans.json"), "[]").unwrap();
        fs::write(old.join("history").join("a.json"), "{}").unwrap();
        fs::write(old.join("history.lock"), "").unwrap();

        // An installer already wrote a config into the new folder.
        fs::create_dir_all(&new).unwrap();
        fs::write(new.join("config.toml"), "installer config").unwrap();

        let report = migrate_dir(&old, &new).unwrap();
        assert!(report.starts_with("copied 2 files"), "{report}");
        assert_eq!(fs::read_to_string(new.join("config.toml")).unwrap(), "installer config");
        assert_eq!(fs::read_to_string(new.join("woggle_bans.json")).unwrap(), "[]");
        assert!(new.join("history").join("a.json").is_file());
        assert!(!new.join("history.lock").exists());
        assert!(old.join("config.toml").is_file(), "the old folder is left alone");

        // A second start does nothing, even if the old folder changed.
        fs::write(old.join("later.json"), "{}").unwrap();
        assert_eq!(migrate_dir(&old, &new), None);
        assert!(!new.join("later.json").exists());
    }

    #[test]
    fn fresh_install_is_marked_so_a_later_halloy_is_not_copied() {
        let root = tempfile::tempdir().unwrap();
        let old = root.path().join("halloy");
        let new = root.path().join("woggle");

        assert!(migrate_dir(&old, &new).unwrap().starts_with("nothing to copy"));

        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("config.toml"), "halloy").unwrap();
        assert_eq!(migrate_dir(&old, &new), None);
        assert!(!new.join("config.toml").exists());
    }

    #[test]
    fn sources_sharing_one_destination_are_both_migrated() {
        let root = tempfile::tempdir().unwrap();
        let old_config = root.path().join("config").join("halloy");
        let old_data = root.path().join("support").join("halloy");
        let new = root.path().join("support").join("woggle");

        fs::create_dir_all(&old_config).unwrap();
        fs::write(old_config.join("config.toml"), "config").unwrap();
        fs::create_dir_all(old_data.join("history")).unwrap();
        fs::write(old_data.join("history").join("a.json"), "{}").unwrap();

        assert!(migrate_dir(&old_config, &new).unwrap().starts_with("copied 1"));
        assert!(migrate_dir(&old_data, &new).unwrap().starts_with("copied 1"));
        assert!(new.join("config.toml").is_file());
        assert!(new.join("history").join("a.json").is_file());

        assert_eq!(migrate_dir(&old_config, &new), None);
        assert_eq!(migrate_dir(&old_data, &new), None);
    }

    #[test]
    fn marker_from_an_earlier_version_still_counts_for_its_source() {
        let root = tempfile::tempdir().unwrap();
        let old_config = root.path().join("config").join("halloy");
        let old_data = root.path().join("support").join("halloy");
        let new = root.path().join("support").join("woggle");

        fs::create_dir_all(&new).unwrap();
        fs::write(
            new.join(LEGACY_MIGRATED_MARKER),
            format!("{}\n", old_config.display()),
        )
        .unwrap();
        fs::create_dir_all(&old_config).unwrap();
        fs::write(old_config.join("config.toml"), "config").unwrap();
        fs::create_dir_all(&old_data).unwrap();
        fs::write(old_data.join("data.json"), "{}").unwrap();

        assert_eq!(migrate_dir(&old_config, &new), None);
        assert!(migrate_dir(&old_data, &new).unwrap().starts_with("copied 1"));
    }
}
