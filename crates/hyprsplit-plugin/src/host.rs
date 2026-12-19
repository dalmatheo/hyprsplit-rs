use crate::ffi;
use hyprsplit_core::{
    format_monitor_json, format_socket2_payload, format_state_json, format_state_text,
    local_to_global, DispatchAction, MonitorView, SplitConfig, SplitStateView,
};

pub(crate) fn apply_action(action: DispatchAction, cfg: SplitConfig) {
    match action {
        DispatchAction::FocusWorkspace { global_id } => focus_workspace(global_id),
        DispatchAction::MoveActiveWindow { global_id, silent } => {
            move_active_to_workspace(global_id, silent);
        }
        DispatchAction::FocusMonitorAndMoveWindow {
            monitor_id,
            global_id,
            silent,
        } => move_and_focus_monitor(monitor_id, global_id, silent),
        DispatchAction::SwapWorkspacesWindows {
            first_ws,
            second_ws,
        } => swap_workspaces(first_ws, second_ws),
        DispatchAction::MoveWindowsToWorkspace {
            addresses,
            global_id,
        } => move_windows(addresses, global_id),
        DispatchAction::Notify { message } => notify_if_enabled(&message, cfg),
        DispatchAction::Noop => {}
    }
}

fn focus_workspace(global_id: u32) {
    // SAFETY: Runs on Hyprland main thread during dispatcher callback.
    unsafe { ffi::hs_host_change_workspace(global_id) };
}

fn move_active_to_workspace(global_id: u32, silent: bool) {
    // SAFETY: Runs on Hyprland main thread during dispatcher callback.
    unsafe { ffi::hs_host_move_active_to_workspace(global_id, silent) };
}

fn swap_workspaces(first_ws: u32, second_ws: u32) {
    // SAFETY: Runs on Hyprland main thread during dispatcher callback.
    unsafe { ffi::hs_host_swap_workspace_windows(first_ws, second_ws) };
}

fn move_and_focus_monitor(monitor_id: i64, global_id: u32, silent: bool) {
    // SAFETY: Runs on Hyprland main thread during dispatcher callback.
    unsafe {
        ffi::hs_host_move_active_to_workspace(global_id, silent);
        if !silent {
            ffi::hs_host_focus_monitor(monitor_id);
        }
    }
}

fn move_windows(addresses: Vec<u64>, global_id: u32) {
    for addr in addresses {
        // SAFETY: Host validates window pointer against live window list.
        unsafe { ffi::hs_host_move_window_to_workspace(addr, global_id) };
    }
}

fn notify_if_enabled(message: &str, cfg: SplitConfig) {
    if !cfg.enable_notifications {
        return;
    }
    ffi::with_c_str(message, |ptr| {
        // SAFETY: ptr is a valid nul-terminated string for this call.
        unsafe { ffi::hs_host_notify(ptr) };
    });
}

pub(crate) fn emit_change(reason: &str, mon: Option<&MonitorView>) {
    let payload = format_socket2_payload(reason, mon);
    let (name, slot, local, global) = match mon {
        Some(m) => (m.name.as_str(), m.slot, m.active_local, m.active_global),
        None => ("", 0, 0, local_to_global(0, 1, 1).unwrap_or(1)),
    };
    ffi::with_c_str(reason, |r_ptr| {
        ffi::with_c_str(name, |n_ptr| {
            ffi::with_c_str(&payload, |p_ptr| {
                // SAFETY: All pointers are valid nul-terminated strings for this call.
                unsafe { ffi::hs_host_emit_event(r_ptr, n_ptr, slot, local, global, p_ptr) };
            });
        });
    });
}

pub(crate) fn normalize_dispatcher(name: &str) -> String {
    if name.starts_with("split-") {
        name.to_string()
    } else {
        format!("split-{name}")
    }
}

pub(crate) fn render_status(state: &SplitStateView, json: bool) -> String {
    if json {
        format_state_json(state)
    } else {
        format_state_text(state)
    }
}

pub(crate) fn render_monitor(state: &SplitStateView, name: Option<&str>, json: bool) -> String {
    let Some(target) = name else {
        return format_error("missing monitor name", json);
    };
    let Some(mon) = state.monitors.iter().find(|m| m.name == target) else {
        return format_error(&format!("unknown monitor: {target}"), json);
    };
    if json {
        format_monitor_json(mon)
    } else {
        format!(
            "{} (slot {}, {}..={}) active={}",
            mon.name, mon.slot, mon.range_start, mon.range_end, mon.active_local
        )
    }
}

pub(crate) fn format_error(msg: &str, json: bool) -> String {
    if json {
        format!(
            "{{\"ok\":false,\"error\":\"{}\"}}",
            hyprsplit_core::json_escape(msg)
        )
    } else {
        format!("error: {msg}")
    }
}
