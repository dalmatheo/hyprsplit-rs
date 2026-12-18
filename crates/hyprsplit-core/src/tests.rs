use crate::*;

fn mon(id: i64, name: &str, active_workspace: u32, focused: bool) -> MonitorSnapshot {
    MonitorSnapshot {
        id,
        name: name.to_string(),
        active_workspace,
        focused,
    }
}

fn ws(id: u32, monitor_id: i64, windows: u32, urgent: bool) -> WorkspaceSnapshot {
    WorkspaceSnapshot {
        id,
        monitor_id,
        windows,
        urgent,
        persistent: true,
    }
}

fn win(address: u64, workspace_id: u32, pinned: bool, special: bool) -> WindowSnapshot {
    WindowSnapshot {
        address,
        workspace_id,
        monitor_id: 0,
        mapped: true,
        pinned,
        special,
    }
}

fn two_monitor_snap() -> RuntimeSnapshot {
    RuntimeSnapshot {
        monitors: vec![mon(0, "DP-1", 2, true), mon(1, "HDMI-A-1", 7, false)],
        workspaces: vec![
            ws(1, 0, 1, false),
            ws(2, 0, 2, false),
            ws(4, 0, 1, true),
            ws(7, 1, 1, false),
        ],
        windows: vec![
            win(101, 2, false, false),
            win(202, 15, false, false),
            win(303, 18, true, false),
            win(404, 19, false, true),
        ],
        focused_monitor: Some(0),
    }
}

fn synced_slots(snap: &RuntimeSnapshot) -> SlotMap {
    let mut slots = SlotMap::default();
    slots.sync(&snap.monitors);
    slots
}

#[test]
fn slot_map_keeps_slots_stable_across_hotplug() {
    let mut snap = two_monitor_snap();
    let mut slots = synced_slots(&snap);
    assert_eq!(slots.slot_for(0), Some(0));
    assert_eq!(slots.slot_for(1), Some(1));

    snap.monitors.remove(0);
    slots.sync(&snap.monitors);
    assert_eq!(slots.slot_for(0), None);
    assert_eq!(slots.slot_for(1), Some(1));

    snap.monitors.push(MonitorSnapshot {
        id: 2,
        name: "eDP-1".to_string(),
        active_workspace: 1,
        focused: false,
    });
    slots.sync(&snap.monitors);
    assert_eq!(slots.slot_for(1), Some(1));
    assert_eq!(slots.slot_for(2), Some(2));

    snap.monitors.push(MonitorSnapshot {
        id: -1,
        name: "HEADLESS-1".to_string(),
        active_workspace: 1,
        focused: false,
    });
    slots.sync(&snap.monitors);
    assert_eq!(slots.slot_for(-1), Some(0));
}

#[test]
fn local_global_conversions_match_ranges() {
    assert_eq!(range_for_slot(0, 5), (1, 5));
    assert_eq!(range_for_slot(1, 5), (6, 10));
    assert_eq!(local_to_global(1, 5, 3), Some(8));
    assert_eq!(local_to_global(1, 5, 0), None);
    assert_eq!(local_to_global(1, 5, 6), None);
    assert_eq!(global_to_local(1, 5, 8), Some(3));
    assert_eq!(global_to_local(1, 5, 5), None);
    assert_eq!(global_to_local(1, 5, 11), None);
}

#[test]
fn workspace_wrapping_and_clamping() {
    let snap = two_monitor_snap();
    let slots = synced_slots(&snap);
    let wrap_cfg = SplitConfig::default();
    let clamp_cfg = SplitConfig {
        enable_wrapping: false,
        ..wrap_cfg
    };

    assert_eq!(
        plan_workspace("-2", &snap, &slots, wrap_cfg),
        Ok(DispatchAction::FocusWorkspace { global_id: 5 })
    );
    assert_eq!(
        plan_workspace("-2", &snap, &slots, clamp_cfg),
        Ok(DispatchAction::FocusWorkspace { global_id: 1 })
    );
    assert_eq!(
        plan_cycle("prev", &snap, &slots, wrap_cfg),
        Ok(DispatchAction::FocusWorkspace { global_id: 1 })
    );
}

#[test]
fn workspace_special_selectors() {
    let snap = two_monitor_snap();
    let mut slots = synced_slots(&snap);
    slots.record_active(0, 5);
    slots.record_active(0, 2);
    let cfg = SplitConfig::default();

    assert_eq!(
        plan_workspace("empty", &snap, &slots, cfg),
        Ok(DispatchAction::FocusWorkspace { global_id: 3 })
    );
    assert_eq!(
        plan_workspace("previous", &snap, &slots, cfg),
        Ok(DispatchAction::FocusWorkspace { global_id: 5 })
    );
    assert_eq!(
        plan_workspace("r+1", &snap, &slots, cfg),
        Ok(DispatchAction::FocusWorkspace { global_id: 4 })
    );
    assert_eq!(
        plan_workspace("r-2", &snap, &slots, cfg),
        Ok(DispatchAction::FocusWorkspace { global_id: 4 })
    );
    assert_eq!(
        plan_workspace("monitor:HDMI-A-1:4", &snap, &slots, cfg),
        Ok(DispatchAction::FocusWorkspace { global_id: 9 })
    );
}

#[test]
fn monitor_swap_and_grab_rogue() {
    let snap = two_monitor_snap();
    let slots = synced_slots(&snap);
    let cfg = SplitConfig::default();

    assert_eq!(
        plan_change_monitor("next", true, &snap, &slots, cfg),
        Ok(DispatchAction::FocusMonitorAndMoveWindow {
            monitor_id: 1,
            global_id: 7,
            silent: true,
        })
    );
    assert_eq!(
        plan_swap_active_workspaces("", &snap, &slots, cfg),
        Ok(DispatchAction::SwapWorkspacesWindows {
            first_ws: 2,
            second_ws: 7,
        })
    );
    assert_eq!(
        plan_grab_rogue_windows(&snap, &slots, cfg),
        Ok(DispatchAction::MoveWindowsToWorkspace {
            addresses: vec![202],
            global_id: 2,
        })
    );
}

#[test]
fn persistent_rules_mark_first_workspace_default() {
    let snap = two_monitor_snap();
    let slots = synced_slots(&snap);
    let rules = workspace_rules(&snap.monitors, &slots, SplitConfig::default());
    assert_eq!(rules.len(), 10);
    assert_eq!(
        rules[0],
        PersistentRule {
            workspace_id: 1,
            monitor_name: "DP-1".to_string(),
            is_default: true,
            persistent: true,
        }
    );
    assert_eq!(
        rules[5],
        PersistentRule {
            workspace_id: 6,
            monitor_name: "HDMI-A-1".to_string(),
            is_default: true,
            persistent: true,
        }
    );
}

#[test]
fn api_formatters_escape_and_render_waybar_and_socket2() {
    assert_eq!(json_escape("a\"b\\c\n"), "a\\\"b\\\\c\\n");
    let snap = two_monitor_snap();
    let slots = synced_slots(&snap);
    let state = build_state_view(&snap, &slots, SplitConfig::default());
    let json = format_state_json(&state);
    assert!(json.contains("\"version\":1"));
    assert!(json.contains("\"focused_monitor\":\"DP-1\""));
    assert!(json.contains("\"active_global\":7"));

    let wb = format_waybar_json(&state, Some("DP-1"));
    assert!(wb.contains("\"text\":\"1• [2] 3 4! 5\""));
    assert!(wb.contains("\"class\":\"urgent\""));
    assert!(wb.contains("\"percentage\":40"));

    let payload = format_socket2_payload("switch", state.monitors.first());
    assert_eq!(payload, "switch,DP-1,0,2,2");
}
