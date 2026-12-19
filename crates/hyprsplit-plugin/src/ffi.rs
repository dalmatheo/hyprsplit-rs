use hyprsplit_core::{
    MonitorSnapshot, RuntimeSnapshot, SplitConfig, WindowSnapshot, WorkspaceSnapshot,
};
use std::ffi::{c_char, CStr, CString};

#[repr(C)]
pub struct HsConfig {
    pub count: u32,
    pub keep_focused: bool,
    pub enable_notifications: bool,
    pub enable_persistent_workspaces: bool,
    pub enable_wrapping: bool,
}

#[repr(C)]
pub struct HsMonitor {
    pub id: i64,
    pub name: *const c_char,
    pub active_workspace: u32,
    pub focused: bool,
}

#[repr(C)]
pub struct HsWorkspace {
    pub id: u32,
    pub monitor_id: i64,
    pub windows: u32,
    pub urgent: bool,
    pub persistent: bool,
}

#[repr(C)]
pub struct HsWindow {
    pub address: u64,
    pub workspace_id: u32,
    pub monitor_id: i64,
    pub mapped: bool,
    pub pinned: bool,
    pub special: bool,
}

#[repr(C)]
pub struct HsSnapshot {
    pub monitors: *const HsMonitor,
    pub monitors_len: usize,
    pub workspaces: *const HsWorkspace,
    pub workspaces_len: usize,
    pub windows: *const HsWindow,
    pub windows_len: usize,
    pub has_focused_monitor: bool,
    pub focused_monitor: i64,
}

extern "C" {
    pub fn hs_host_change_workspace(global_id: u32);
    pub fn hs_host_move_active_to_workspace(global_id: u32, silent: bool);
    pub fn hs_host_move_window_to_workspace(window_ptr: u64, global_id: u32);
    pub fn hs_host_focus_monitor(monitor_id: i64);
    pub fn hs_host_apply_workspace_rule(
        global_id: u32,
        monitor_name: *const c_char,
        is_default: bool,
        persistent: bool,
    );
    pub fn hs_host_ensure_workspace_on_monitor(
        global_id: u32,
        monitor_id: i64,
        persistent: bool,
        switch_to_it: bool,
        keep_focused: bool,
    );
    pub fn hs_host_swap_workspace_windows(ws_a: u32, ws_b: u32);
    pub fn hs_host_notify(message: *const c_char);
    pub fn hs_host_emit_event(
        reason: *const c_char,
        monitor_name: *const c_char,
        slot: u32,
        active_local: u32,
        active_global: u32,
        socket2_payload: *const c_char,
    );
}

pub fn cfg_from_raw(raw: *const HsConfig) -> SplitConfig {
    if raw.is_null() {
        return SplitConfig::default();
    }
    // SAFETY: Caller passes a valid pointer to HsConfig for the call duration.
    let cfg = unsafe { &*raw };
    SplitConfig {
        count: cfg.count,
        keep_focused: cfg.keep_focused,
        enable_notifications: cfg.enable_notifications,
        enable_persistent_workspaces: cfg.enable_persistent_workspaces,
        enable_wrapping: cfg.enable_wrapping,
    }
    .sanitized()
}

pub fn cstr_to_string(ptr: *const c_char) -> String {
    if ptr.is_null() {
        return String::new();
    }
    // SAFETY: Caller guarantees nul-terminated UTF-8 or valid bytes for ptr.
    unsafe { CStr::from_ptr(ptr) }
        .to_string_lossy()
        .into_owned()
}

pub fn snapshot_from_raw(raw: *const HsSnapshot) -> RuntimeSnapshot {
    if raw.is_null() {
        return RuntimeSnapshot::default();
    }
    // SAFETY: Caller passes valid array pointers matching their lengths.
    let snap = unsafe { &*raw };
    RuntimeSnapshot {
        monitors: read_monitors(snap.monitors, snap.monitors_len),
        workspaces: read_workspaces(snap.workspaces, snap.workspaces_len),
        windows: read_windows(snap.windows, snap.windows_len),
        focused_monitor: snap.has_focused_monitor.then_some(snap.focused_monitor),
    }
}

fn read_monitors(ptr: *const HsMonitor, len: usize) -> Vec<MonitorSnapshot> {
    if ptr.is_null() || len == 0 {
        return Vec::new();
    }
    // SAFETY: ptr is valid for len HsMonitor entries during the callback.
    let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
    slice
        .iter()
        .map(|m| MonitorSnapshot {
            id: m.id,
            name: cstr_to_string(m.name),
            active_workspace: m.active_workspace,
            focused: m.focused,
        })
        .collect()
}

fn read_workspaces(ptr: *const HsWorkspace, len: usize) -> Vec<WorkspaceSnapshot> {
    if ptr.is_null() || len == 0 {
        return Vec::new();
    }
    // SAFETY: ptr is valid for len HsWorkspace entries during the callback.
    let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
    slice
        .iter()
        .map(|w| WorkspaceSnapshot {
            id: w.id,
            monitor_id: w.monitor_id,
            windows: w.windows,
            urgent: w.urgent,
            persistent: w.persistent,
        })
        .collect()
}

fn read_windows(ptr: *const HsWindow, len: usize) -> Vec<WindowSnapshot> {
    if ptr.is_null() || len == 0 {
        return Vec::new();
    }
    // SAFETY: ptr is valid for len HsWindow entries during the callback.
    let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
    slice
        .iter()
        .map(|w| WindowSnapshot {
            address: w.address,
            workspace_id: w.workspace_id,
            monitor_id: w.monitor_id,
            mapped: w.mapped,
            pinned: w.pinned,
            special: w.special,
        })
        .collect()
}

pub fn into_c_string(text: &str) -> *mut c_char {
    let cleaned = if text.contains('\0') {
        text.replace('\0', "")
    } else {
        text.to_string()
    };
    CString::new(cleaned)
        .map(CString::into_raw)
        .unwrap_or(std::ptr::null_mut())
}

pub fn with_c_str(text: &str, f: impl FnOnce(*const c_char)) {
    if let Ok(cs) = CString::new(text.replace('\0', "")) {
        f(cs.as_ptr());
    }
}

pub fn free_c_string(ptr: *mut c_char) {
    if ptr.is_null() {
        return;
    }
    // SAFETY: ptr was produced by CString::into_raw in into_c_string.
    unsafe {
        drop(CString::from_raw(ptr));
    }
}
