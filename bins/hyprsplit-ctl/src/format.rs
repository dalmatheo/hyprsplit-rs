use hyprsplit_client::{MonitorState, SplitState, WorkspaceState};
use hyprsplit_core::json_escape;
use std::fmt::Write;

pub fn format_state_text(state: &SplitState) -> String {
    let mut out = String::new();
    for mon in &state.monitors {
        out.push_str(&format_monitor_text(mon));
        out.push('\n');
    }
    out
}

pub fn format_monitor_text(mon: &MonitorState) -> String {
    let marker = if mon.focused { "*" } else { " " };
    let mut out = format!(
        "{marker} {} (slot {}, {}..={}) active={} [",
        mon.name, mon.slot, mon.range_start, mon.range_end, mon.active_local
    );
    for (idx, ws) in mon.workspaces.iter().enumerate() {
        if idx > 0 {
            out.push(' ');
        }
        write_workspace_token(&mut out, ws);
    }
    out.push(']');
    out
}

fn write_workspace_token(out: &mut String, ws: &WorkspaceState) {
    if ws.active {
        let _ = write!(out, "[{}]", ws.local);
    } else if ws.urgent {
        let _ = write!(out, "!{}", ws.local);
    } else if ws.occupied {
        let _ = write!(out, "{}+", ws.local);
    } else {
        let _ = write!(out, "{}", ws.local);
    }
}

pub fn format_state_json(state: &SplitState) -> String {
    let mut out = format!(
        "{{\"version\":{},\"count\":{},\"focused_monitor\":\"{}\",\"monitors\":[",
        state.version,
        state.count,
        json_escape(&state.focused_monitor)
    );
    for (idx, mon) in state.monitors.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str(&format_monitor_json(mon));
    }
    out.push_str("]}");
    out
}

pub fn format_monitor_json(mon: &MonitorState) -> String {
    let mut out = format!(
        "{{\"id\":{},\"slot\":{},\"name\":\"{}\",\"focused\":{},\"range_start\":{},\"range_end\":{},\"active_local\":{},\"active_global\":{},\"workspaces\":[",
        mon.id,
        mon.slot,
        json_escape(&mon.name),
        mon.focused,
        mon.range_start,
        mon.range_end,
        mon.active_local,
        mon.active_global
    );
    for (idx, ws) in mon.workspaces.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        let _ = write!(
            out,
            "{{\"local\":{},\"global\":{},\"windows\":{},\"active\":{},\"occupied\":{},\"urgent\":{},\"persistent\":{}}}",
            ws.local, ws.global, ws.windows, ws.active, ws.occupied, ws.urgent, ws.persistent
        );
    }
    out.push_str("]}");
    out
}

pub fn normalize_action(name: &str) -> &str {
    name.strip_prefix("split-").unwrap_or(name)
}
