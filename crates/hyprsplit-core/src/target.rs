use crate::config::SplitConfig;
use crate::mapping::{global_to_local, local_to_global, range_for_slot, SlotMap};
use crate::model::{MonitorSnapshot, RuntimeSnapshot};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TargetSpec<'a> {
    Local(u32),
    MonitorLocal(&'a str, u32),
    Relative(i32),
    OccupiedRelative(i32),
    Empty,
    Previous,
}

pub(crate) fn resolve_workspace_arg(
    arg: &str,
    snap: &RuntimeSnapshot,
    slots: &SlotMap,
    cfg: SplitConfig,
) -> Result<u32, String> {
    let spec = parse_workspace_target(arg)?;
    if let TargetSpec::MonitorLocal(name, local) = spec {
        let mon = snap
            .monitors
            .iter()
            .find(|m| m.name == name)
            .ok_or_else(|| format!("unknown monitor: {name}"))?;
        let slot = slots
            .slot_for(mon.id)
            .ok_or_else(|| format!("monitor has no slot: {name}"))?;
        return local_to_global(slot, cfg.count, local)
            .ok_or_else(|| format!("workspace out of range: {local}"));
    }
    let mon = focused_monitor(snap)?;
    let slot = slots
        .slot_for(mon.id)
        .ok_or_else(|| "focused monitor has no assigned slot".to_string())?;
    let current = global_to_local(slot, cfg.count, mon.active_workspace).unwrap_or(1);
    let local = pick_local_target(spec, mon.id, slot, current, snap, slots, cfg);
    local_to_global(slot, cfg.count, local)
        .ok_or_else(|| format!("workspace out of range: {local}"))
}

fn parse_workspace_target(raw: &str) -> Result<TargetSpec<'_>, String> {
    let s = raw.trim();
    if s.is_empty() {
        return Err("missing workspace target".to_string());
    }
    if let Some(rest) = s.strip_prefix("monitor:") {
        let (name, idx) = rest
            .rsplit_once(':')
            .ok_or_else(|| format!("invalid monitor target: {s}"))?;
        let local = idx
            .parse::<u32>()
            .map_err(|_| format!("invalid workspace index: {idx}"))?;
        return Ok(TargetSpec::MonitorLocal(name, local));
    }
    parse_simple_target(s)
}

fn parse_simple_target(s: &str) -> Result<TargetSpec<'_>, String> {
    match s {
        "next" => Ok(TargetSpec::Relative(1)),
        "prev" => Ok(TargetSpec::Relative(-1)),
        "empty" | "e" => Ok(TargetSpec::Empty),
        "previous" | "last" => Ok(TargetSpec::Previous),
        _ if s.starts_with("r+") || s.starts_with("r-") => s[1..]
            .parse::<i32>()
            .map(TargetSpec::OccupiedRelative)
            .map_err(|_| format!("invalid occupied offset: {s}")),
        _ if s.starts_with('+') || s.starts_with('-') => s
            .parse::<i32>()
            .map(TargetSpec::Relative)
            .map_err(|_| format!("invalid relative offset: {s}")),
        _ => s
            .parse::<u32>()
            .map(TargetSpec::Local)
            .map_err(|_| format!("invalid workspace target: {s}")),
    }
}

fn pick_local_target(
    spec: TargetSpec<'_>,
    mon_id: i64,
    slot: u32,
    current: u32,
    snap: &RuntimeSnapshot,
    slots: &SlotMap,
    cfg: SplitConfig,
) -> u32 {
    match spec {
        TargetSpec::Local(n) | TargetSpec::MonitorLocal(_, n) => n,
        TargetSpec::Relative(delta) => step_local(current, delta, cfg.count, cfg.enable_wrapping),
        TargetSpec::OccupiedRelative(delta) => step_occupied(slot, current, delta, snap, cfg),
        TargetSpec::Empty => first_empty(slot, current, snap, cfg.count),
        TargetSpec::Previous => slots.previous_local(mon_id).unwrap_or(current),
    }
}

fn step_local(current: u32, delta: i32, count: u32, wrap: bool) -> u32 {
    let max = count.max(1) as i64;
    let raw = (current as i64 - 1) + delta as i64;
    if wrap {
        (raw.rem_euclid(max) + 1) as u32
    } else {
        (raw.clamp(0, max - 1) + 1) as u32
    }
}

fn step_occupied(
    slot: u32,
    current: u32,
    delta: i32,
    snap: &RuntimeSnapshot,
    cfg: SplitConfig,
) -> u32 {
    let occupied: Vec<u32> = (1..=cfg.count)
        .filter(|&local| is_local_occupied(slot, local, snap, cfg.count))
        .collect();
    if occupied.is_empty() {
        return current;
    }
    let idx = occupied.iter().position(|&l| l == current).unwrap_or(0) as i64;
    let len = occupied.len() as i64;
    let target = if cfg.enable_wrapping {
        (idx + delta as i64).rem_euclid(len)
    } else {
        (idx + delta as i64).clamp(0, len - 1)
    };
    occupied[target as usize]
}

fn first_empty(slot: u32, current: u32, snap: &RuntimeSnapshot, count: u32) -> u32 {
    (1..=count)
        .find(|&local| !is_local_occupied(slot, local, snap, count))
        .unwrap_or(current)
}

fn is_local_occupied(slot: u32, local: u32, snap: &RuntimeSnapshot, count: u32) -> bool {
    let Some(global) = local_to_global(slot, count, local) else {
        return false;
    };
    snap.workspaces
        .iter()
        .any(|w| w.id == global && w.windows > 0)
}

pub(crate) fn focused_monitor(snap: &RuntimeSnapshot) -> Result<&MonitorSnapshot, String> {
    if let Some(id) = snap.focused_monitor {
        if let Some(mon) = snap.monitors.iter().find(|m| m.id == id) {
            return Ok(mon);
        }
    }
    snap.monitors
        .iter()
        .find(|m| m.focused)
        .or_else(|| snap.monitors.first())
        .ok_or_else(|| "no active monitors".to_string())
}

pub(crate) fn resolve_target_monitor<'a>(
    arg: &str,
    current_id: i64,
    snap: &'a RuntimeSnapshot,
    slots: &SlotMap,
) -> Result<&'a MonitorSnapshot, String> {
    let mut ordered: Vec<&MonitorSnapshot> = snap.monitors.iter().collect();
    ordered.sort_by_key(|m| slots.slot_for(m.id).unwrap_or(u32::MAX));
    if ordered.is_empty() {
        return Err("no active monitors".to_string());
    }
    match arg.trim() {
        "next" | "+1" => pick_relative_monitor(&ordered, current_id, 1),
        "prev" | "-1" => pick_relative_monitor(&ordered, current_id, -1),
        other => find_monitor_by_key(&ordered, other),
    }
}

fn pick_relative_monitor<'a>(
    ordered: &[&'a MonitorSnapshot],
    current_id: i64,
    delta: i64,
) -> Result<&'a MonitorSnapshot, String> {
    let idx = ordered.iter().position(|m| m.id == current_id).unwrap_or(0) as i64;
    let next = (idx + delta).rem_euclid(ordered.len() as i64) as usize;
    Ok(ordered[next])
}

fn find_monitor_by_key<'a>(
    ordered: &[&'a MonitorSnapshot],
    key: &str,
) -> Result<&'a MonitorSnapshot, String> {
    if let Some(mon) = ordered.iter().copied().find(|m| m.name == key) {
        return Ok(mon);
    }
    if let Ok(id) = key.parse::<i64>() {
        if let Some(mon) = ordered.iter().copied().find(|m| m.id == id) {
            return Ok(mon);
        }
    }
    Err(format!("unknown monitor: {key}"))
}

pub(crate) fn active_global_for(
    mon: &MonitorSnapshot,
    slots: &SlotMap,
    cfg: SplitConfig,
) -> Result<u32, String> {
    let slot = slots
        .slot_for(mon.id)
        .ok_or_else(|| format!("monitor has no slot: {}", mon.name))?;
    let local = global_to_local(slot, cfg.count, mon.active_workspace).unwrap_or(1);
    local_to_global(slot, cfg.count, local).ok_or_else(|| "invalid workspace".to_string())
}

pub(crate) fn assigned_ranges(
    snap: &RuntimeSnapshot,
    slots: &SlotMap,
    count: u32,
) -> Vec<(u32, u32)> {
    snap.monitors
        .iter()
        .filter_map(|m| slots.slot_for(m.id).map(|s| range_for_slot(s, count)))
        .collect()
}
