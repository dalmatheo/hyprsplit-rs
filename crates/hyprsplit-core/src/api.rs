use crate::model::{MonitorView, SplitStateView, WorkspaceView};
use std::fmt::Write;

pub fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

pub fn format_state_json(state: &SplitStateView) -> String {
    let mut out = String::from("{");
    let _ = write!(
        out,
        "\"version\":{},\"count\":{},\"focused_monitor\":\"{}\",\"monitors\":[",
        state.version,
        state.count,
        json_escape(&state.focused_monitor)
    );
    for (idx, mon) in state.monitors.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        write_monitor_json(&mut out, mon);
    }
    out.push_str("]}");
    out
}

pub fn format_monitor_json(mon: &MonitorView) -> String {
    let mut out = String::new();
    write_monitor_json(&mut out, mon);
    out
}

fn write_monitor_json(out: &mut String, mon: &MonitorView) {
    let _ = write!(
        out,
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
        write_workspace_json(out, ws);
    }
    out.push_str("]}");
}

fn write_workspace_json(out: &mut String, ws: &WorkspaceView) {
    let _ = write!(
        out,
        "{{\"local\":{},\"global\":{},\"windows\":{},\"active\":{},\"occupied\":{},\"urgent\":{},\"persistent\":{}}}",
        ws.local, ws.global, ws.windows, ws.active, ws.occupied, ws.urgent, ws.persistent
    );
}

pub fn format_state_text(state: &SplitStateView) -> String {
    let mut out = String::new();
    for mon in &state.monitors {
        let marker = if mon.focused { "*" } else { " " };
        let _ = write!(
            out,
            "{marker} {} (slot {}, {}..={}) active={} [",
            mon.name, mon.slot, mon.range_start, mon.range_end, mon.active_local
        );
        write_workspaces_text(&mut out, &mon.workspaces);
        out.push_str("]\n");
    }
    out
}

fn write_workspaces_text(out: &mut String, workspaces: &[WorkspaceView]) {
    for (idx, ws) in workspaces.iter().enumerate() {
        if idx > 0 {
            out.push(' ');
        }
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
}

pub fn format_waybar_json(state: &SplitStateView, monitor_filter: Option<&str>) -> String {
    let Some(mon) = select_monitor(state, monitor_filter) else {
        return "{\"text\":\"\",\"alt\":\"\",\"tooltip\":\"no monitor\",\"class\":\"empty\",\"percentage\":0}".to_string();
    };
    let text = format_waybar_text(&mon.workspaces);
    let tooltip = format_waybar_tooltip(mon);
    let class = waybar_class(mon);
    let pct = waybar_percentage(mon.active_local, state.count);
    format!(
        "{{\"text\":\"{}\",\"alt\":\"{}\",\"tooltip\":\"{}\",\"class\":\"{}\",\"percentage\":{}}}",
        json_escape(&text),
        json_escape(&mon.active_local.to_string()),
        json_escape(&tooltip),
        json_escape(class),
        pct
    )
}

fn select_monitor<'a>(
    state: &'a SplitStateView,
    monitor_filter: Option<&str>,
) -> Option<&'a MonitorView> {
    if let Some(name) = monitor_filter {
        return state.monitors.iter().find(|m| m.name == name);
    }
    state
        .monitors
        .iter()
        .find(|m| m.focused)
        .or_else(|| state.monitors.first())
}

fn format_waybar_text(workspaces: &[WorkspaceView]) -> String {
    let mut out = String::new();
    for (idx, ws) in workspaces.iter().enumerate() {
        if idx > 0 {
            out.push(' ');
        }
        if ws.active {
            let _ = write!(out, "[{}]", ws.local);
        } else if ws.urgent {
            let _ = write!(out, "{}!", ws.local);
        } else if ws.occupied {
            let _ = write!(out, "{}•", ws.local);
        } else {
            let _ = write!(out, "{}", ws.local);
        }
    }
    out
}

fn format_waybar_tooltip(mon: &MonitorView) -> String {
    let mut out = format!("{} (slot {})", mon.name, mon.slot);
    for ws in &mon.workspaces {
        let _ = write!(
            out,
            "\nws {} (id {}): {} window(s)",
            ws.local, ws.global, ws.windows
        );
    }
    out
}

fn waybar_class(mon: &MonitorView) -> &'static str {
    if mon.workspaces.iter().any(|w| w.urgent) {
        "urgent"
    } else if mon.focused {
        "focused"
    } else {
        "unfocused"
    }
}

fn waybar_percentage(active_local: u32, count: u32) -> u32 {
    let max = count.max(1);
    active_local.saturating_mul(100) / max
}

pub fn format_socket2_payload(reason: &str, mon: Option<&MonitorView>) -> String {
    match mon {
        Some(m) => format!(
            "{},{},{},{},{}",
            reason, m.name, m.slot, m.active_local, m.active_global
        ),
        None => format!("{reason},,0,0,0"),
    }
}
