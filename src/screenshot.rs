//! `woggle --screenshot <scene> --out <file.png>`: renders one wiki screenshot.
//!
//! The first process only sets things up: a throwaway portable folder with a
//! config, the test IRC server (tools/testircd.py), and then it starts Woggle
//! again inside that folder. The inner Woggle opens the scene with its own
//! messages, waits until it is drawn, saves the window through iced and exits.
//! Scenes and crops: tools/wiki-scenes.toml.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use data::lists::ListKind;
use data::target::Channel;
use iced::Task;

use crate::modal::flag_viewer::{Action as FlagAction, Cell};
use crate::modal::scoutlink::{Action as SettingsAction, Tab};
use crate::screen::dashboard;
use crate::screen::dashboard::{pane, sidebar};
use crate::widget::context_menu;
use crate::{Message, modal};

const LOOK: &str = include_str!("../tools/wiki-config.toml");
const TABLE: &str = include_str!("../tools/wiki-scenes.toml");
const CHILD_ENV: &str = "WOGGLE_SCREENSHOT_CHILD";
const IRCD_ENV: &str = "WOGGLE_TESTIRCD";
pub const CHANNEL: &str = "#scandinavia";
const CHANNELS: [&str; 5] =
    ["#danmark", "#help", "#norge", "#scandinavia", "#sverige"];
const WINDOW: (u32, u32) = (1280, 800);
/// Users in the channel when the seed is complete: R3dOp and the five bots.
const USERS: usize = 6;
/// The test server says the seed lines a moment after the join; give the
/// client time to take them in, plus the WHO and CTCP answers.
const SETTLE: Duration = Duration::from_secs(6);
const DRAW: Duration = Duration::from_millis(1500);
const GIVE_UP: Duration = Duration::from_secs(90);

#[derive(Debug, Clone)]
pub struct Request {
    pub scene: String,
    pub out: PathBuf,
    crop: (u32, u32, u32, u32),
}

static REQUEST: OnceLock<Request> = OnceLock::new();

fn table() -> Vec<(String, String, String)> {
    let table: toml::Table = TABLE.parse().expect("wiki-scenes.toml is valid");
    table["scene"]
        .as_array()
        .expect("scene list")
        .iter()
        .map(|item| {
            let get = |key: &str| {
                item[key].as_str().expect("scene field").to_string()
            };
            (get("scene"), get("image"), get("crop"))
        })
        .collect()
}

fn parse_crop(text: &str) -> Option<(u32, u32, u32, u32)> {
    let (size, offset) = text.split_once('+')?;
    let (w, h) = size.split_once('x')?;
    let (x, y) = offset.split_once('+')?;
    Some((w.parse().ok()?, h.parse().ok()?, x.parse().ok()?, y.parse().ok()?))
}

/// Looks for `--screenshot <scene> --out <file>`. `list` prints the scenes and exits.
pub fn parse(args: &[String]) -> Result<Option<Request>, String> {
    let Some(at) = args.iter().position(|arg| arg == "--screenshot") else {
        return Ok(None);
    };
    let scene = args
        .get(at + 1)
        .ok_or("--screenshot needs a scene name (try `--screenshot list`)")?;

    if scene == "list" {
        for (name, image, _) in table() {
            println!("{name}\t{image}");
        }
        std::process::exit(0);
    }

    let (_, _, crop) = table()
        .into_iter()
        .find(|(name, _, _)| name == scene)
        .ok_or_else(|| {
            format!("unknown scene {scene:?} (try `--screenshot list`)")
        })?;
    let out = args
        .iter()
        .position(|arg| arg == "--out")
        .and_then(|at| args.get(at + 1))
        .ok_or("--screenshot needs --out <file.png>")?;

    Ok(Some(Request {
        scene: scene.clone(),
        out: PathBuf::from(out),
        crop: parse_crop(&crop).ok_or("bad crop in wiki-scenes.toml")?,
    }))
}

pub fn is_child() -> bool {
    std::env::var_os(CHILD_ENV).is_some()
}

pub fn set_request(request: Request) {
    let _ = REQUEST.set(request);
}

fn find_ircd() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os(IRCD_ENV) {
        return Some(PathBuf::from(path));
    }
    let mut dirs = vec![std::env::current_dir().ok()?];
    let exe = std::env::current_exe().ok()?;
    dirs.extend(exe.ancestors().skip(1).take(5).map(Path::to_path_buf));
    dirs.into_iter()
        .map(|dir| dir.join("tools").join("testircd.py"))
        .find(|path| path.is_file())
}

fn free_port() -> std::io::Result<u16> {
    Ok(std::net::TcpListener::bind("127.0.0.1:0")?.local_addr()?.port())
}

/// Starts the test server and the inner Woggle; returns the exit code.
pub fn supervise(request: &Request) -> i32 {
    match run_child(request) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("screenshot {}: {error}", request.scene);
            1
        }
    }
}

/// The scene windows must never open on a real desktop: winit prefers Wayland
/// whenever it is set, even with DISPLAY pointing at Xvfb.
fn check_display() -> Result<(), String> {
    if std::env::args().any(|arg| arg == "--allow-visible") {
        return Ok(());
    }
    let set = |name| std::env::var_os(name).is_some_and(|v| !v.is_empty());
    if set("WAYLAND_DISPLAY") || set("WAYLAND_SOCKET") {
        return Err("WAYLAND_DISPLAY is set, so the window would open on the real desktop. Run with `env -u WAYLAND_DISPLAY -u WAYLAND_SOCKET DISPLAY=:77 WINIT_UNIX_BACKEND=x11` (or pass --allow-visible)".into());
    }
    if !set("DISPLAY") {
        return Err("DISPLAY is not set; start an Xvfb and point DISPLAY at it (or pass --allow-visible)".into());
    }
    Ok(())
}

fn run_child(request: &Request) -> Result<i32, String> {
    check_display()?;
    let ircd = find_ircd().ok_or_else(|| {
        format!("tools/testircd.py not found (set {IRCD_ENV} to its path)")
    })?;
    let dir = std::env::temp_dir()
        .join(format!("woggle-screenshot-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    let port = free_port().map_err(|e| e.to_string())?;
    let control = free_port().map_err(|e| e.to_string())?;
    let channels = CHANNELS.map(|c| format!("\"{c}\"")).join(", ");
    let config = format!(
        "check_for_update_on_launch = false\ntheme = \"woggle-night\"\n\n\
         [servers.test]\nnickname = \"R3dOp\"\nserver = \"127.0.0.1\"\n\
         port = {port}\nuse_tls = false\nchannels = [{channels}]\n\n\
         [scoutlink]\nlanguage = \"no\"\nservers = [\"test\"]\n\n\
         [scoutlink.ntfy]\nenabled = true\ntopic = \"woggle-demo-r3dop-7f3k\"\n\n\
         [scoutlink.autoreply]\nenabled = true\n\n{LOOK}"
    );
    std::fs::write(dir.join("config.toml"), config)
        .map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("window.json"),
        format!(
            "{{\"size\":{{\"width\":{}.0,\"height\":{}.0}}}}",
            WINDOW.0, WINDOW.1
        ),
    )
    .map_err(|e| e.to_string())?;

    let mut server = Command::new("python3")
        .arg(&ircd)
        .args(["--port", &port.to_string(), "--control", &control.to_string()])
        .arg("--seed")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot start python3 {}: {e}", ircd.display()))?;
    std::thread::sleep(Duration::from_millis(600));

    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let status = Command::new(exe)
        .args(["--screenshot", &request.scene, "--out"])
        .arg(&request.out)
        .env("WOGGLE_PORTABLE_DIR", &dir)
        .env(CHILD_ENV, "1")
        .env("WINIT_UNIX_BACKEND", "x11")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("WAYLAND_SOCKET")
        .status();

    let _ = server.kill();
    let _ = server.wait();
    let _ = std::fs::remove_dir_all(&dir);

    Ok(status.map_err(|e| e.to_string())?.code().unwrap_or(1))
}

/// The inner Woggle's progress towards the picture.
pub struct Run {
    request: Request,
    started: Instant,
    ready_at: Option<Instant>,
    opened_at: Option<Instant>,
    focused: bool,
    shot: bool,
}

pub fn run() -> Option<Run> {
    REQUEST.get().map(|request| Run {
        request: request.clone(),
        started: Instant::now(),
        ready_at: None,
        opened_at: None,
        focused: false,
        shot: false,
    })
}

fn fail(message: &str) -> ! {
    eprintln!("screenshot: {message}");
    std::process::exit(1)
}

pub enum Step {
    Wait,
    /// Show the channel in the pane.
    Focus(Channel),
    /// Run the scene's messages.
    Open,
    Capture,
}

impl Run {
    pub fn scene(&self) -> &str {
        &self.request.scene
    }

    /// `channel`: the seed channel and how many users it has so far.
    pub fn step(&mut self, channel: Option<(Channel, usize)>) -> Step {
        if self.started.elapsed() > GIVE_UP {
            fail("timed out before the scene was drawn");
        }
        let Some((channel, _)) =
            channel.filter(|(_, users)| *users >= USERS)
        else {
            return Step::Wait;
        };
        let ready_at = *self.ready_at.get_or_insert_with(Instant::now);

        if !self.focused {
            self.focused = true;
            return Step::Focus(channel);
        }
        if ready_at.elapsed() < SETTLE {
            return Step::Wait;
        }
        match self.opened_at {
            None => {
                self.opened_at = Some(Instant::now());
                Step::Open
            }
            Some(at) if at.elapsed() >= DRAW && !self.shot => {
                self.shot = true;
                Step::Capture
            }
            Some(_) => Step::Wait,
        }
    }

    /// Crops the window picture, writes the PNG and exits.
    pub fn save(&self, shot: &iced::window::Screenshot) -> ! {
        let (w, h, x, y) = self.request.crop;
        let (width, height) = (shot.size.width, shot.size.height);
        if (width, height) != WINDOW {
            fail(&format!(
                "window is {width}x{height}, expected {}x{}",
                WINDOW.0, WINDOW.1
            ));
        }
        let Some(image) =
            image::RgbaImage::from_raw(width, height, shot.rgba.to_vec())
        else {
            fail("window picture has the wrong size")
        };
        if x + w > width || y + h > height {
            fail("crop is outside the window");
        }
        let cropped = image::imageops::crop_imm(&image, x, y, w, h).to_image();
        if let Some(parent) = self
            .request
            .out
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Err(error) = cropped.save(&self.request.out) {
            fail(&format!(
                "cannot write {}: {error}",
                self.request.out.display()
            ));
        }
        std::process::exit(0)
    }
}

fn dashboard_message(message: dashboard::Message) -> Task<Message> {
    Task::done(Message::Dashboard(message))
}

fn settings_tab(tab: Tab) -> Task<Message> {
    dashboard_message(dashboard::Message::Sidebar(
        sidebar::Message::OpenScoutLinkSettings,
    ))
    .chain(Task::done(Message::Modal(modal::Message::ScoutLink(
        SettingsAction::Tab(tab),
    ))))
}

/// The Keys tab with Ctrl+Shift+Tab pressed on the first row, which another
/// action already uses.
fn keyboard_conflict() -> Task<Message> {
    use iced::keyboard::key::Named;
    use iced::keyboard::{Key, Modifiers};

    let settings =
        |action| Task::done(Message::Modal(modal::Message::ScoutLink(action)));
    let key_bind = data::shortcut::KeyBind::from((
        Key::Named(Named::Tab),
        Modifiers::CTRL | Modifiers::SHIFT,
    ));

    settings_tab(Tab::Keyboard)
        .chain(settings(SettingsAction::KeyCapture(0)))
        .chain(settings(SettingsAction::KeyEvent(
            crate::modal::scoutlink::CaptureEvent::Press(key_bind),
        )))
}

/// The messages that open a scene. `pane` is the focused pane, for scenes that
/// act on it. Scenes that need the app's own state (WHOIS) are in main.rs.
pub fn open(
    scene: &str,
    pane: Option<(iced::window::Id, iced::widget::pane_grid::Pane)>,
) -> Option<Task<Message>> {
    let sidebar_message = |message| {
        dashboard_message(dashboard::Message::Sidebar(message))
    };
    Some(match scene {
        "channel:flags" | "channel:nicklist" => Task::none(),
        "panel" => context_menu::open("user:Nora".to_string()),
        "menu" => context_menu::open("menu".to_string()),
        "quick-chat" => context_menu::open("quick".to_string()),
        "woglog" => sidebar_message(sidebar::Message::OpenWoglog),
        "chat-logs" => sidebar_message(sidebar::Message::OpenChatLogs),
        "channel:modes" => {
            let (window, pane) = pane?;
            dashboard_message(dashboard::Message::Pane(
                window,
                pane::Message::OpenChannelModes(pane),
            ))
        }
        "flag-viewer" => sidebar_message(sidebar::Message::OpenFlagLists),
        "flag-viewer:list" => sidebar_message(sidebar::Message::OpenFlagLists)
            .chain(Task::done(Message::Modal(modal::Message::FlagViewer(
                FlagAction::Show(Some(Cell::Flag(4, "no".to_string()))),
            )))),
        "config-editor" => dashboard_message(dashboard::Message::Shortcut(
            data::shortcut::Command::OpenConfigEditor,
            false,
        )),
        "list-editor" => dashboard_message(dashboard::Message::OpenListEditor(
            ListKind::Flag {
                category: "swear".to_string(),
                language: "no".to_string(),
            },
        )),
        "settings:appearance" => settings_tab(Tab::Appearance),
        "settings:moderation" => settings_tab(Tab::Moderation),
        "settings:autoreply" => settings_tab(Tab::AutoReply),
        "settings:flags" => settings_tab(Tab::Flags),
        "settings:ntfy" => settings_tab(Tab::Ntfy),
        "settings:connection" => settings_tab(Tab::Connection),
        "settings:keyboard" => settings_tab(Tab::Keyboard),
        "settings:keyboard-conflict" => keyboard_conflict(),
        _ => return None,
    })
}
