use std::fmt;

#[derive(Debug)]
pub enum ClientError {
    NotRunning,
    NoRuntimeDir,
    Io(std::io::Error),
    Parse(String),
    Hyprland(String),
}

impl fmt::Display for ClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotRunning => f.write_str("HYPRLAND_INSTANCE_SIGNATURE is not set"),
            Self::NoRuntimeDir => f.write_str("XDG_RUNTIME_DIR is not set"),
            Self::Io(err) => write!(f, "io error: {err}"),
            Self::Parse(msg) => write!(f, "parse error: {msg}"),
            Self::Hyprland(msg) => write!(f, "hyprland error: {msg}"),
        }
    }
}

impl std::error::Error for ClientError {}

impl From<std::io::Error> for ClientError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceState {
    pub local: u32,
    pub global: u32,
    pub windows: u32,
    pub active: bool,
    pub occupied: bool,
    pub urgent: bool,
    pub persistent: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorState {
    pub id: i64,
    pub slot: u32,
    pub name: String,
    pub focused: bool,
    pub range_start: u32,
    pub range_end: u32,
    pub active_local: u32,
    pub active_global: u32,
    pub workspaces: Vec<WorkspaceState>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitState {
    pub version: u32,
    pub count: u32,
    pub focused_monitor: String,
    pub monitors: Vec<MonitorState>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SplitEvent {
    Changed {
        reason: String,
        monitor: String,
        slot: u32,
        active_local: u32,
        active_global: u32,
    },
    Raw {
        name: String,
        payload: String,
    },
}
