pub mod config;
pub mod mapping;
pub mod model;

pub use config::{SplitConfig, MAX_COUNT, MIN_COUNT};
pub use mapping::{
    build_state_view, global_to_local, local_to_global, range_for_slot, workspace_rules, SlotMap,
};
pub use model::{
    MonitorSnapshot, MonitorView, PersistentRule, RuntimeSnapshot, SplitStateView, WindowSnapshot,
    WorkspaceSnapshot, WorkspaceView, API_VERSION,
};
