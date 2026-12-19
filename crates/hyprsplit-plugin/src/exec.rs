use crate::ffi;
use crate::host::{apply_action, emit_change};
use hyprsplit_core::{DispatchAction, MonitorView, PersistentRule, SplitConfig};
use std::sync::atomic::{AtomicBool, Ordering};

static IN_SYNC: AtomicBool = AtomicBool::new(false);

pub(crate) struct SyncGuard;

impl SyncGuard {
    pub(crate) fn acquire() -> Option<Self> {
        (!IN_SYNC.swap(true, Ordering::SeqCst)).then_some(Self)
    }
}

impl Drop for SyncGuard {
    fn drop(&mut self) {
        IN_SYNC.store(false, Ordering::SeqCst);
    }
}

pub(crate) struct EnsureOp {
    pub global_id: u32,
    pub monitor_id: i64,
    pub persistent: bool,
    pub switch_to_it: bool,
    pub keep_focused: bool,
}

pub(crate) struct EventPlan {
    pub rules: Vec<PersistentRule>,
    pub ensures: Vec<EnsureOp>,
    pub emit_reason: String,
    pub emit_mon: Option<MonitorView>,
}

pub(crate) struct DispatchPlan {
    pub action: DispatchAction,
    pub emit_reason: String,
    pub emit_mon: Option<MonitorView>,
}

pub(crate) enum HyprctlPlan {
    Reply(String),
    Dispatch { plan: DispatchPlan, json: bool },
}

pub(crate) fn execute_event_plan(plan: EventPlan) {
    apply_rules(&plan.rules);
    apply_ensure_ops(&plan.ensures);
    emit_change(&plan.emit_reason, plan.emit_mon.as_ref());
}

pub(crate) fn execute_dispatch_plan(plan: DispatchPlan, cfg: SplitConfig) {
    apply_action(plan.action, cfg);
    emit_change(&plan.emit_reason, plan.emit_mon.as_ref());
}

fn apply_rules(rules: &[PersistentRule]) {
    for rule in rules {
        ffi::with_c_str(&rule.monitor_name, |name_ptr| {
            // SAFETY: name_ptr is a valid nul-terminated string for this call.
            unsafe {
                ffi::hs_host_apply_workspace_rule(
                    rule.workspace_id,
                    name_ptr,
                    rule.is_default,
                    rule.persistent,
                );
            }
        });
    }
}

fn apply_ensure_ops(ops: &[EnsureOp]) {
    for op in ops {
        // SAFETY: Host function runs synchronously on Hyprland's main thread.
        unsafe {
            ffi::hs_host_ensure_workspace_on_monitor(
                op.global_id,
                op.monitor_id,
                op.persistent,
                op.switch_to_it,
                op.keep_focused,
            );
        }
    }
}
