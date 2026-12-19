mod exec;
mod ffi;
mod host;
mod runtime;

use exec::{HyprctlPlan, SyncGuard};
use ffi::{HsConfig, HsSnapshot};
use runtime::PluginRuntime;
use std::ffi::c_char;
use std::sync::{Mutex, OnceLock};

fn runtime_lock() -> &'static Mutex<PluginRuntime> {
    static STATE: OnceLock<Mutex<PluginRuntime>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(PluginRuntime::default()))
}

fn with_runtime<T>(f: impl FnOnce(&mut PluginRuntime) -> T) -> Option<T> {
    runtime_lock().lock().ok().map(|mut guard| f(&mut guard))
}

#[no_mangle]
pub extern "C" fn hs_rust_init() {
    let _ = with_runtime(PluginRuntime::reset);
}

#[no_mangle]
pub extern "C" fn hs_rust_exit() {
    let _ = with_runtime(PluginRuntime::reset);
}

#[no_mangle]
pub extern "C" fn hs_rust_on_event(
    event_name: *const c_char,
    snap: *const HsSnapshot,
    cfg: *const HsConfig,
) {
    let Some(_guard) = SyncGuard::acquire() else {
        return;
    };
    let event = ffi::cstr_to_string(event_name);
    let snapshot = ffi::snapshot_from_raw(snap);
    let config = ffi::cfg_from_raw(cfg);
    let Some(plan) = with_runtime(|rt| rt.plan_event(&event, &snapshot, config)) else {
        return;
    };
    exec::execute_event_plan(plan);
}

/// # Safety
/// Pointers must be valid for the call duration or null.
#[no_mangle]
pub unsafe extern "C" fn hs_rust_dispatch(
    dispatcher: *const c_char,
    arg: *const c_char,
    snap: *const HsSnapshot,
    cfg: *const HsConfig,
    err_out: *mut *mut c_char,
) -> bool {
    let name = ffi::cstr_to_string(dispatcher);
    let argument = ffi::cstr_to_string(arg);
    let snapshot = ffi::snapshot_from_raw(snap);
    let config = ffi::cfg_from_raw(cfg);
    let result = with_runtime(|rt| rt.plan_dispatch(&name, &argument, &snapshot, config))
        .unwrap_or_else(|| Err("runtime lock poisoned".to_string()));
    match result {
        Ok(plan) => {
            if let Some(_guard) = SyncGuard::acquire() {
                exec::execute_dispatch_plan(plan, config);
            }
            true
        }
        Err(msg) => {
            if !err_out.is_null() {
                // SAFETY: Caller supplies a writable err_out pointer on failure.
                *err_out = ffi::into_c_string(&msg);
            }
            false
        }
    }
}

#[no_mangle]
pub extern "C" fn hs_rust_hyprctl(
    args: *const c_char,
    json_format: bool,
    snap: *const HsSnapshot,
    cfg: *const HsConfig,
) -> *mut c_char {
    let argument = ffi::cstr_to_string(args);
    let snapshot = ffi::snapshot_from_raw(snap);
    let config = ffi::cfg_from_raw(cfg);
    let Some(plan) = with_runtime(|rt| rt.plan_hyprctl(&argument, json_format, &snapshot, config))
    else {
        return ffi::into_c_string("error");
    };
    let out = match plan {
        HyprctlPlan::Reply(reply) => reply,
        HyprctlPlan::Dispatch { plan, json } => {
            if let Some(_guard) = SyncGuard::acquire() {
                exec::execute_dispatch_plan(plan, config);
            }
            if json {
                "{\"ok\":true}".to_string()
            } else {
                "ok".to_string()
            }
        }
    };
    ffi::into_c_string(&out)
}

#[no_mangle]
pub extern "C" fn hs_rust_free_string(ptr: *mut c_char) {
    ffi::free_c_string(ptr);
}

#[no_mangle]
pub extern "C" fn hs_rust_version() -> *const c_char {
    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr().cast()
}
