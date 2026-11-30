use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ContextMenu {
    pub padding: Padding,
    pub show_user_metadata: bool,
    /// Custom action panel shown in the nickname menu (e.g. ScoutLink).
    pub panel: Option<Panel>,
}

impl Default for ContextMenu {
    fn default() -> Self {
        Self {
            padding: Padding::default(),
            show_user_metadata: true,
            panel: None,
        }
    }
}

#[derive(Debug, Copy, Clone, Deserialize)]
#[serde(default)]
pub struct Padding {
    pub entry: [u16; 2],
}

impl Default for Padding {
    fn default() -> Self {
        Self { entry: [5, 5] }
    }
}

/// A grid of buttons in the nickname context menu.
///
/// Every button runs one or more input lines (like typing them), after
/// replacing `$nick`, `$channel`, `$host`, `$mask` (`*!ident@host` like the
/// official ScoutLink scripts) and `$mask_host` (`*!*@host`); both fall back to
/// `nick!*@*` when the host is unknown. `/delay N` waits N seconds.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct Panel {
    pub title: String,
    /// Only show the panel on these servers (empty = all).
    pub servers: Vec<String>,
    /// Only show the panel when you are op in the channel.
    pub only_when_op: bool,
    pub columns: Vec<String>,
    pub rows: Vec<PanelRow>,
    pub chips_title: String,
    pub chips: Vec<PanelButton>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct PanelRow {
    pub label: String,
    /// One list of input lines per column.
    pub commands: Vec<Vec<String>>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct PanelButton {
    pub label: String,
    pub commands: Vec<String>,
}
