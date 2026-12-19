use crate::exec::{DispatchPlan, EnsureOp, EventPlan, HyprctlPlan};
use crate::host::{format_error, normalize_dispatcher, render_monitor, render_status};
use hyprsplit_core::{
    build_state_view, format_waybar_json, global_to_local, plan_change_monitor, plan_cycle,
    plan_grab_rogue_windows, plan_move_to_workspace, plan_swap_active_workspaces, plan_workspace,
    range_for_slot, workspace_rules, DispatchAction, RuntimeSnapshot, SlotMap, SplitConfig,
};

#[derive(Default)]
pub struct PluginRuntime {
    slots: SlotMap,
}

impl PluginRuntime {
    pub fn reset(&mut self) {
        self.slots.clear();
    }

    pub fn plan_event(
        &mut self,
        event: &str,
        snap: &RuntimeSnapshot,
        cfg: SplitConfig,
    ) -> EventPlan {
        self.slots.sync(&snap.monitors);
        self.record_active_workspaces(snap, cfg);

        let (rules, ensures) = if needs_resync(event) {
            (
                workspace_rules(&snap.monitors, &self.slots, cfg),
                self.build_ensure_ops(snap, cfg),
            )
        } else {
            (Vec::new(), Vec::new())
        };

        let state = build_state_view(snap, &self.slots, cfg);
        let emit_mon = state
            .monitors
            .iter()
            .find(|m| m.focused)
            .or_else(|| state.monitors.first())
            .cloned();

        EventPlan {
            rules,
            ensures,
            emit_reason: event.to_string(),
            emit_mon,
        }
    }

    pub fn plan_dispatch(
        &mut self,
        dispatcher: &str,
        arg: &str,
        snap: &RuntimeSnapshot,
        cfg: SplitConfig,
    ) -> Result<DispatchPlan, String> {
        self.slots.sync(&snap.monitors);
        let action = plan_dispatcher(dispatcher, arg, snap, &self.slots, cfg)?;
        let state = build_state_view(snap, &self.slots, cfg);
        let emit_mon = state.monitors.iter().find(|m| m.focused).cloned();
        Ok(DispatchPlan {
            action,
            emit_reason: dispatcher.to_string(),
            emit_mon,
        })
    }

    pub fn plan_hyprctl(
        &mut self,
        args: &str,
        json: bool,
        snap: &RuntimeSnapshot,
        cfg: SplitConfig,
    ) -> HyprctlPlan {
        self.slots.sync(&snap.monitors);
        let state = build_state_view(snap, &self.slots, cfg);
        let mut parts = args.split_whitespace();
        let cmd = parts.next().unwrap_or("status");
        match cmd {
            "status" => HyprctlPlan::Reply(render_status(&state, json)),
            "monitor" => HyprctlPlan::Reply(render_monitor(&state, parts.next(), json)),
            "waybar" => HyprctlPlan::Reply(format_waybar_json(&state, parts.next())),
            "dispatch" => {
                self.plan_hyprctl_dispatch(parts.next(), parts.collect(), snap, cfg, json)
            }
            other => HyprctlPlan::Reply(format_error(&format!("unknown command: {other}"), json)),
        }
    }

    fn plan_hyprctl_dispatch(
        &mut self,
        action: Option<&str>,
        rest: Vec<&str>,
        snap: &RuntimeSnapshot,
        cfg: SplitConfig,
        json: bool,
    ) -> HyprctlPlan {
        let Some(name) = action else {
            return HyprctlPlan::Reply(format_error("missing dispatcher name", json));
        };
        let normalized = normalize_dispatcher(name);
        let arg = rest.join(" ");
        match self.plan_dispatch(&normalized, &arg, snap, cfg) {
            Ok(plan) => HyprctlPlan::Dispatch { plan, json },
            Err(err) => HyprctlPlan::Reply(format_error(&err, json)),
        }
    }

    fn record_active_workspaces(&mut self, snap: &RuntimeSnapshot, cfg: SplitConfig) {
        for mon in &snap.monitors {
            let Some(slot) = self.slots.slot_for(mon.id) else {
                continue;
            };
            if let Some(local) = global_to_local(slot, cfg.count, mon.active_workspace) {
                self.slots.record_active(mon.id, local);
            }
        }
    }

    fn build_ensure_ops(&self, snap: &RuntimeSnapshot, cfg: SplitConfig) -> Vec<EnsureOp> {
        let mut ops = Vec::new();
        for mon in &snap.monitors {
            let Some(slot) = self.slots.slot_for(mon.id) else {
                continue;
            };
            let (start, end) = range_for_slot(slot, cfg.count);
            let outside = global_to_local(slot, cfg.count, mon.active_workspace).is_none();
            let target = if outside { start } else { mon.active_workspace };
            for ws_id in start..=end {
                ops.push(EnsureOp {
                    global_id: ws_id,
                    monitor_id: mon.id,
                    persistent: cfg.enable_persistent_workspaces,
                    switch_to_it: outside && ws_id == target,
                    keep_focused: cfg.keep_focused,
                });
            }
        }
        ops
    }
}

fn needs_resync(event: &str) -> bool {
    matches!(
        event,
        "init" | "monitor_added" | "monitor_removed" | "config_reloaded"
    )
}

fn plan_dispatcher(
    name: &str,
    arg: &str,
    snap: &RuntimeSnapshot,
    slots: &SlotMap,
    cfg: SplitConfig,
) -> Result<DispatchAction, String> {
    match name {
        "split-workspace" => plan_workspace(arg, snap, slots, cfg),
        "split-movetoworkspace" => plan_move_to_workspace(arg, false, snap, slots, cfg),
        "split-movetoworkspacesilent" => plan_move_to_workspace(arg, true, snap, slots, cfg),
        "split-cycleworkspaces" => plan_cycle(arg, snap, slots, cfg),
        "split-changemonitor" => plan_change_monitor(arg, false, snap, slots, cfg),
        "split-changemonitorsilent" => plan_change_monitor(arg, true, snap, slots, cfg),
        "split-swapactiveworkspaces" => plan_swap_active_workspaces(arg, snap, slots, cfg),
        "split-grabroguewindows" => plan_grab_rogue_windows(snap, slots, cfg),
        other => Err(format!("unknown dispatcher: {other}")),
    }
}
