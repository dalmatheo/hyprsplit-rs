pub mod config;
pub mod model;

pub use config::{SplitConfig, MAX_COUNT, MIN_COUNT};
pub use model::{
    MonitorSnapshot, MonitorView, PersistentRule, RuntimeSnapshot, SplitStateView, WindowSnapshot,
    WorkspaceSnapshot, WorkspaceView, API_VERSION,
};
