mod decode;
mod json;
mod socket;
#[cfg(test)]
mod tests;
mod types;

pub use decode::{parse_monitor_json, parse_state_json};
pub use socket::{
    event_socket_path, parse_event_line, request_socket_path, send_request, EventStream,
};
pub use types::{ClientError, MonitorState, SplitEvent, SplitState, WorkspaceState};

pub fn get_state() -> Result<SplitState, ClientError> {
    let raw = send_request("j/hyprsplit status")?;
    parse_state_json(&raw)
}

pub fn get_monitor(name: &str) -> Result<MonitorState, ClientError> {
    let raw = send_request(&format!("j/hyprsplit monitor {name}"))?;
    parse_monitor_json(&raw)
}

pub fn get_waybar(monitor: Option<&str>) -> Result<String, ClientError> {
    let req = match monitor {
        Some(name) => format!("j/hyprsplit waybar {name}"),
        None => "j/hyprsplit waybar".to_string(),
    };
    send_request(&req).map(|s| s.trim().to_string())
}

pub fn dispatch(name: &str, arg: &str) -> Result<(), ClientError> {
    let short = name.strip_prefix("split-").unwrap_or(name);
    let req = if arg.is_empty() {
        format!("hyprsplit dispatch {short}")
    } else {
        format!("hyprsplit dispatch {short} {arg}")
    };
    let reply = send_request(&req)?;
    match reply.trim() {
        "ok" => Ok(()),
        other => Err(ClientError::Hyprland(other.to_string())),
    }
}

pub fn focus_workspace(local: u32) -> Result<(), ClientError> {
    dispatch("workspace", &local.to_string())
}

pub fn focus_monitor_workspace(monitor: &str, local: u32) -> Result<(), ClientError> {
    dispatch("workspace", &format!("monitor:{monitor}:{local}"))
}

pub fn move_to_workspace(local: u32, silent: bool) -> Result<(), ClientError> {
    let name = if silent {
        "movetoworkspacesilent"
    } else {
        "movetoworkspace"
    };
    dispatch(name, &local.to_string())
}

pub fn cycle_workspaces(direction: &str) -> Result<(), ClientError> {
    dispatch("cycleworkspaces", direction)
}

pub fn change_monitor(target: &str, silent: bool) -> Result<(), ClientError> {
    let name = if silent {
        "changemonitorsilent"
    } else {
        "changemonitor"
    };
    dispatch(name, target)
}

pub fn swap_active_workspaces(target: &str) -> Result<(), ClientError> {
    dispatch("swapactiveworkspaces", target)
}

pub fn grab_rogue_windows() -> Result<(), ClientError> {
    dispatch("grabroguewindows", "")
}

pub fn subscribe() -> Result<EventStream, ClientError> {
    EventStream::connect()
}
