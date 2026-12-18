pub const API_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorSnapshot {
    pub id: i64,
    pub name: String,
    pub active_workspace: u32,
    pub focused: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceSnapshot {
    pub id: u32,
    pub monitor_id: i64,
    pub windows: u32,
    pub urgent: bool,
    pub persistent: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowSnapshot {
    pub address: u64,
    pub workspace_id: u32,
    pub monitor_id: i64,
    pub mapped: bool,
    pub pinned: bool,
    pub special: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuntimeSnapshot {
    pub monitors: Vec<MonitorSnapshot>,
    pub workspaces: Vec<WorkspaceSnapshot>,
    pub windows: Vec<WindowSnapshot>,
    pub focused_monitor: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceView {
    pub local: u32,
    pub global: u32,
    pub windows: u32,
    pub active: bool,
    pub occupied: bool,
    pub urgent: bool,
    pub persistent: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorView {
    pub id: i64,
    pub slot: u32,
    pub name: String,
    pub focused: bool,
    pub range_start: u32,
    pub range_end: u32,
    pub active_local: u32,
    pub active_global: u32,
    pub workspaces: Vec<WorkspaceView>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitStateView {
    pub version: u32,
    pub count: u32,
    pub focused_monitor: String,
    pub monitors: Vec<MonitorView>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersistentRule {
    pub workspace_id: u32,
    pub monitor_name: String,
    pub is_default: bool,
    pub persistent: bool,
}
