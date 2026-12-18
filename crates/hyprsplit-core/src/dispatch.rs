use crate::config::SplitConfig;
use crate::mapping::SlotMap;
use crate::model::RuntimeSnapshot;
use crate::target::{
    active_global_for, assigned_ranges, focused_monitor, resolve_target_monitor,
    resolve_workspace_arg,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DispatchAction {
    FocusWorkspace {
        global_id: u32,
    },
    MoveActiveWindow {
        global_id: u32,
        silent: bool,
    },
    FocusMonitorAndMoveWindow {
        monitor_id: i64,
        global_id: u32,
        silent: bool,
    },
    SwapWorkspacesWindows {
        first_ws: u32,
        second_ws: u32,
    },
    MoveWindowsToWorkspace {
        addresses: Vec<u64>,
        global_id: u32,
    },
    Notify {
        message: String,
    },
    Noop,
}

pub fn plan_workspace(
    arg: &str,
    snap: &RuntimeSnapshot,
    slots: &SlotMap,
    cfg: SplitConfig,
) -> Result<DispatchAction, String> {
    let global_id = resolve_workspace_arg(arg, snap, slots, cfg.sanitized())?;
    Ok(DispatchAction::FocusWorkspace { global_id })
}

pub fn plan_move_to_workspace(
    arg: &str,
    silent: bool,
    snap: &RuntimeSnapshot,
    slots: &SlotMap,
    cfg: SplitConfig,
) -> Result<DispatchAction, String> {
    let global_id = resolve_workspace_arg(arg, snap, slots, cfg.sanitized())?;
    Ok(DispatchAction::MoveActiveWindow { global_id, silent })
}

pub fn plan_cycle(
    arg: &str,
    snap: &RuntimeSnapshot,
    slots: &SlotMap,
    cfg: SplitConfig,
) -> Result<DispatchAction, String> {
    let trimmed = arg.trim();
    let delta = if trimmed.is_empty() || trimmed == "next" {
        "+1"
    } else if trimmed == "prev" {
        "-1"
    } else {
        trimmed
    };
    plan_workspace(delta, snap, slots, cfg)
}

pub fn plan_change_monitor(
    arg: &str,
    silent: bool,
    snap: &RuntimeSnapshot,
    slots: &SlotMap,
    cfg: SplitConfig,
) -> Result<DispatchAction, String> {
    let cfg = cfg.sanitized();
    let current = focused_monitor(snap)?;
    let target = resolve_target_monitor(arg, current.id, snap, slots)?;
    if target.id == current.id {
        return Ok(DispatchAction::Noop);
    }
    let global_id = active_global_for(target, slots, cfg)?;
    Ok(DispatchAction::FocusMonitorAndMoveWindow {
        monitor_id: target.id,
        global_id,
        silent,
    })
}

pub fn plan_swap_active_workspaces(
    arg: &str,
    snap: &RuntimeSnapshot,
    slots: &SlotMap,
    cfg: SplitConfig,
) -> Result<DispatchAction, String> {
    let cfg = cfg.sanitized();
    let current = focused_monitor(snap)?;
    let selector = if arg.trim().is_empty() { "next" } else { arg };
    let target = resolve_target_monitor(selector, current.id, snap, slots)?;
    if target.id == current.id {
        return Ok(DispatchAction::Noop);
    }
    let first_ws = active_global_for(current, slots, cfg)?;
    let second_ws = active_global_for(target, slots, cfg)?;
    Ok(DispatchAction::SwapWorkspacesWindows {
        first_ws,
        second_ws,
    })
}

pub fn plan_grab_rogue_windows(
    snap: &RuntimeSnapshot,
    slots: &SlotMap,
    cfg: SplitConfig,
) -> Result<DispatchAction, String> {
    let cfg = cfg.sanitized();
    let current = focused_monitor(snap)?;
    let dest = active_global_for(current, slots, cfg)?;
    let ranges = assigned_ranges(snap, slots, cfg.count);
    let addresses: Vec<u64> = snap
        .windows
        .iter()
        .filter(|w| w.mapped && !w.pinned && !w.special)
        .filter(|w| {
            !ranges
                .iter()
                .any(|&(s, e)| w.workspace_id >= s && w.workspace_id <= e)
        })
        .map(|w| w.address)
        .collect();
    if addresses.is_empty() {
        return Ok(DispatchAction::Noop);
    }
    Ok(DispatchAction::MoveWindowsToWorkspace {
        addresses,
        global_id: dest,
    })
}
