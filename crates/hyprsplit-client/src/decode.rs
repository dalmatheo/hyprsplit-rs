use crate::json::{Parser, Value};
use crate::types::{ClientError, MonitorState, SplitState, WorkspaceState};
use std::collections::BTreeMap;

pub fn parse_state_json(input: &str) -> Result<SplitState, ClientError> {
    let obj = parse_object_root(input)?;
    let monitors = req_arr(&obj, "monitors")?
        .iter()
        .map(decode_monitor_value)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(SplitState {
        version: req_u32(&obj, "version")?,
        count: req_u32(&obj, "count")?,
        focused_monitor: req_str(&obj, "focused_monitor")?,
        monitors,
    })
}

pub fn parse_monitor_json(input: &str) -> Result<MonitorState, ClientError> {
    let val = Parser::new(input).parse_value()?;
    decode_monitor_value(&val)
}

fn parse_object_root(input: &str) -> Result<BTreeMap<String, Value>, ClientError> {
    match Parser::new(input).parse_value()? {
        Value::Obj(map) => {
            if let Some(Value::Str(err)) = map.get("error") {
                return Err(ClientError::Hyprland(err.clone()));
            }
            Ok(map)
        }
        _ => Err(ClientError::Parse("expected JSON object".to_string())),
    }
}

fn decode_monitor_value(val: &Value) -> Result<MonitorState, ClientError> {
    let Value::Obj(map) = val else {
        return Err(ClientError::Parse("expected monitor object".to_string()));
    };
    let workspaces = req_arr(map, "workspaces")?
        .iter()
        .map(decode_workspace_value)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(MonitorState {
        id: req_i64(map, "id")?,
        slot: req_u32(map, "slot")?,
        name: req_str(map, "name")?,
        focused: req_bool(map, "focused")?,
        range_start: req_u32(map, "range_start")?,
        range_end: req_u32(map, "range_end")?,
        active_local: req_u32(map, "active_local")?,
        active_global: req_u32(map, "active_global")?,
        workspaces,
    })
}

fn decode_workspace_value(val: &Value) -> Result<WorkspaceState, ClientError> {
    let Value::Obj(map) = val else {
        return Err(ClientError::Parse("expected workspace object".to_string()));
    };
    Ok(WorkspaceState {
        local: req_u32(map, "local")?,
        global: req_u32(map, "global")?,
        windows: req_u32(map, "windows")?,
        active: req_bool(map, "active")?,
        occupied: req_bool(map, "occupied")?,
        urgent: req_bool(map, "urgent")?,
        persistent: req_bool(map, "persistent")?,
    })
}

fn req_i64(map: &BTreeMap<String, Value>, key: &str) -> Result<i64, ClientError> {
    match map.get(key) {
        Some(Value::Num(n)) => Ok(*n),
        _ => Err(ClientError::Parse(format!("missing integer field: {key}"))),
    }
}

fn req_u32(map: &BTreeMap<String, Value>, key: &str) -> Result<u32, ClientError> {
    u32::try_from(req_i64(map, key)?)
        .map_err(|_| ClientError::Parse(format!("invalid u32 field: {key}")))
}

fn req_bool(map: &BTreeMap<String, Value>, key: &str) -> Result<bool, ClientError> {
    match map.get(key) {
        Some(Value::Bool(b)) => Ok(*b),
        _ => Err(ClientError::Parse(format!("missing bool field: {key}"))),
    }
}

fn req_str(map: &BTreeMap<String, Value>, key: &str) -> Result<String, ClientError> {
    match map.get(key) {
        Some(Value::Str(s)) => Ok(s.clone()),
        _ => Err(ClientError::Parse(format!("missing string field: {key}"))),
    }
}

fn req_arr<'a>(map: &'a BTreeMap<String, Value>, key: &str) -> Result<&'a [Value], ClientError> {
    match map.get(key) {
        Some(Value::Arr(items)) => Ok(items.as_slice()),
        _ => Err(ClientError::Parse(format!("missing array field: {key}"))),
    }
}
