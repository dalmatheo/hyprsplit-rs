use crate::config::SplitConfig;
use crate::model::{
    MonitorSnapshot, MonitorView, PersistentRule, RuntimeSnapshot, SplitStateView,
    WorkspaceSnapshot, WorkspaceView, API_VERSION,
};
use std::collections::{BTreeMap, HashSet};

#[derive(Debug, Clone, Default)]
pub struct SlotMap {
    slots: BTreeMap<i64, u32>,
    prev_local: BTreeMap<i64, u32>,
    last_local: BTreeMap<i64, u32>,
}

impl SlotMap {
    pub fn sync(&mut self, monitors: &[MonitorSnapshot]) {
        let live: HashSet<i64> = monitors.iter().map(|m| m.id).collect();
        self.slots.retain(|id, _| live.contains(id));
        self.prev_local.retain(|id, _| live.contains(id));
        self.last_local.retain(|id, _| live.contains(id));

        let mut used: HashSet<u32> = self.slots.values().copied().collect();
        for mon in monitors {
            if self.slots.contains_key(&mon.id) {
                continue;
            }
            let slot = pick_slot(mon.id, &used);
            used.insert(slot);
            self.slots.insert(mon.id, slot);
        }
    }

    pub fn slot_for(&self, monitor_id: i64) -> Option<u32> {
        self.slots.get(&monitor_id).copied()
    }

    pub fn record_active(&mut self, monitor_id: i64, local: u32) {
        if let Some(&current) = self.last_local.get(&monitor_id) {
            if current != local {
                self.prev_local.insert(monitor_id, current);
            }
        }
        self.last_local.insert(monitor_id, local);
    }

    pub fn previous_local(&self, monitor_id: i64) -> Option<u32> {
        self.prev_local.get(&monitor_id).copied()
    }

    pub fn clear(&mut self) {
        self.slots.clear();
        self.prev_local.clear();
        self.last_local.clear();
    }
}

fn pick_slot(monitor_id: i64, used: &HashSet<u32>) -> u32 {
    if let Ok(preferred) = u32::try_from(monitor_id) {
        if !used.contains(&preferred) {
            return preferred;
        }
    }
    (0..)
        .find(|candidate| !used.contains(candidate))
        .unwrap_or(0)
}

pub fn range_for_slot(slot: u32, count: u32) -> (u32, u32) {
    let per = count.max(1);
    let start = slot.saturating_mul(per).saturating_add(1);
    let end = slot.saturating_add(1).saturating_mul(per);
    (start, end)
}

pub fn local_to_global(slot: u32, count: u32, local: u32) -> Option<u32> {
    let per = count.max(1);
    if local == 0 || local > per {
        return None;
    }
    slot.checked_mul(per)?.checked_add(local)
}

pub fn global_to_local(slot: u32, count: u32, global: u32) -> Option<u32> {
    let (start, end) = range_for_slot(slot, count);
    if global < start || global > end {
        return None;
    }
    Some(global - start + 1)
}

pub fn workspace_rules(
    monitors: &[MonitorSnapshot],
    slots: &SlotMap,
    cfg: SplitConfig,
) -> Vec<PersistentRule> {
    let cfg = cfg.sanitized();
    let mut rules = Vec::new();
    for mon in monitors {
        let Some(slot) = slots.slot_for(mon.id) else {
            continue;
        };
        let (start, end) = range_for_slot(slot, cfg.count);
        for ws_id in start..=end {
            rules.push(PersistentRule {
                workspace_id: ws_id,
                monitor_name: mon.name.clone(),
                is_default: ws_id == start,
                persistent: cfg.enable_persistent_workspaces,
            });
        }
    }
    rules
}

pub fn build_state_view(
    snap: &RuntimeSnapshot,
    slots: &SlotMap,
    cfg: SplitConfig,
) -> SplitStateView {
    let cfg = cfg.sanitized();
    let ws_by_id: BTreeMap<u32, &WorkspaceSnapshot> =
        snap.workspaces.iter().map(|w| (w.id, w)).collect();
    let mut monitors: Vec<MonitorView> = snap
        .monitors
        .iter()
        .filter_map(|m| build_monitor_view(m, slots.slot_for(m.id)?, &ws_by_id, snap, cfg))
        .collect();
    monitors.sort_by_key(|m| m.slot);
    let focused_monitor = monitors
        .iter()
        .find(|m| m.focused)
        .map(|m| m.name.clone())
        .unwrap_or_default();

    SplitStateView {
        version: API_VERSION,
        count: cfg.count,
        focused_monitor,
        monitors,
    }
}

fn build_monitor_view(
    mon: &MonitorSnapshot,
    slot: u32,
    ws_by_id: &BTreeMap<u32, &WorkspaceSnapshot>,
    snap: &RuntimeSnapshot,
    cfg: SplitConfig,
) -> Option<MonitorView> {
    let (range_start, range_end) = range_for_slot(slot, cfg.count);
    let focused = snap
        .focused_monitor
        .map(|id| id == mon.id)
        .unwrap_or(mon.focused);
    let active_local = global_to_local(slot, cfg.count, mon.active_workspace).unwrap_or(1);
    let active_global = local_to_global(slot, cfg.count, active_local).unwrap_or(range_start);
    let workspaces = (1..=cfg.count)
        .map(|local| build_workspace_view(slot, cfg.count, local, active_local, ws_by_id))
        .collect();

    Some(MonitorView {
        id: mon.id,
        slot,
        name: mon.name.clone(),
        focused,
        range_start,
        range_end,
        active_local,
        active_global,
        workspaces,
    })
}

fn build_workspace_view(
    slot: u32,
    count: u32,
    local: u32,
    active_local: u32,
    ws_by_id: &BTreeMap<u32, &WorkspaceSnapshot>,
) -> WorkspaceView {
    let global = local_to_global(slot, count, local).unwrap_or(local);
    let ws = ws_by_id.get(&global).copied();
    let windows = ws.map(|w| w.windows).unwrap_or(0);
    WorkspaceView {
        local,
        global,
        windows,
        active: local == active_local,
        occupied: windows > 0,
        urgent: ws.is_some_and(|w| w.urgent),
        persistent: ws.is_some_and(|w| w.persistent),
    }
}
