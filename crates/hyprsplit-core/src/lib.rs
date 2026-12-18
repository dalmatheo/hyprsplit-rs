pub mod api;
pub mod config;
pub mod dispatch;
pub mod mapping;
pub mod model;
mod target;
#[cfg(test)]
mod tests;

pub use api::{
    format_monitor_json, format_socket2_payload, format_state_json, format_state_text,
    format_waybar_json, json_escape,
};
pub use config::{SplitConfig, MAX_COUNT, MIN_COUNT};
pub use dispatch::{
    plan_change_monitor, plan_cycle, plan_grab_rogue_windows, plan_move_to_workspace,
    plan_swap_active_workspaces, plan_workspace, DispatchAction,
};
pub use mapping::{
    build_state_view, global_to_local, local_to_global, range_for_slot, workspace_rules, SlotMap,
};
pub use model::{
    MonitorSnapshot, MonitorView, PersistentRule, RuntimeSnapshot, SplitStateView, WindowSnapshot,
    WorkspaceSnapshot, WorkspaceView, API_VERSION,
};
