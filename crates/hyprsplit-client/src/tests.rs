use crate::*;

const SAMPLE_STATE: &str = r#"{
    "version": 1,
    "count": 5,
    "focused_monitor": "DP-1",
    "monitors": [
        {
            "id": 0,
            "slot": 0,
            "name": "DP-1",
            "focused": true,
            "range_start": 1,
            "range_end": 5,
            "active_local": 2,
            "active_global": 2,
            "workspaces": [
                {"local": 1, "global": 1, "windows": 0, "active": false, "occupied": false, "urgent": false, "persistent": true},
                {"local": 2, "global": 2, "windows": 3, "active": true, "occupied": true, "urgent": false, "persistent": true}
            ]
        }
    ]
}"#;

#[test]
fn parses_state_and_monitor_json() {
    let state = parse_state_json(SAMPLE_STATE).unwrap();
    assert_eq!(state.version, 1);
    assert_eq!(state.count, 5);
    assert_eq!(state.focused_monitor, "DP-1");
    assert_eq!(state.monitors.len(), 1);
    assert_eq!(state.monitors[0].active_local, 2);
    assert_eq!(state.monitors[0].workspaces[1].windows, 3);
    assert!(state.monitors[0].workspaces[1].active);

    let mon_json = r#"{"id":1,"slot":1,"name":"HDMI\"-A","focused":false,"range_start":6,"range_end":10,"active_local":3,"active_global":8,"workspaces":[]}"#;
    let mon = parse_monitor_json(mon_json).unwrap();
    assert_eq!(mon.name, "HDMI\"-A");
    assert_eq!(mon.slot, 1);
    assert_eq!(mon.active_global, 8);
}

#[test]
fn reports_plugin_errors_and_malformed_json() {
    let err = parse_state_json(r#"{"ok":false,"error":"unknown monitor: DP-9"}"#).unwrap_err();
    assert!(matches!(err, ClientError::Hyprland(msg) if msg == "unknown monitor: DP-9"));
    assert!(parse_state_json("{bad").is_err());
    assert!(parse_monitor_json("[]").is_err());
}

#[test]
fn parses_socket2_event_lines() {
    assert_eq!(
        parse_event_line("hyprsplit>>switch,DP-1,0,2,2\n"),
        Some(SplitEvent::Changed {
            reason: "switch".to_string(),
            monitor: "DP-1".to_string(),
            slot: 0,
            active_local: 2,
            active_global: 2,
        })
    );
    assert_eq!(
        parse_event_line("workspacev2>>3,3"),
        Some(SplitEvent::Raw {
            name: "workspacev2".to_string(),
            payload: "3,3".to_string(),
        })
    );
    assert_eq!(parse_event_line("no-delimiter"), None);
    assert_eq!(parse_event_line("hyprsplit>>bad-payload"), None);
}
