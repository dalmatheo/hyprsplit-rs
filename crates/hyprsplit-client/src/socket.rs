use crate::types::{ClientError, SplitEvent};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

fn hypr_socket_path(filename: &str) -> Result<PathBuf, ClientError> {
    let sig = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").map_err(|_| ClientError::NotRunning)?;
    let runtime = std::env::var("XDG_RUNTIME_DIR").map_err(|_| ClientError::NoRuntimeDir)?;
    Ok(PathBuf::from(runtime).join("hypr").join(sig).join(filename))
}

pub fn request_socket_path() -> Result<PathBuf, ClientError> {
    hypr_socket_path(".socket.sock")
}

pub fn event_socket_path() -> Result<PathBuf, ClientError> {
    hypr_socket_path(".socket2.sock")
}

pub fn send_request(req: &str) -> Result<String, ClientError> {
    let path = request_socket_path()?;
    let mut stream = UnixStream::connect(path)?;
    stream.write_all(req.as_bytes())?;
    stream.flush()?;
    let mut reply = String::new();
    stream.read_to_string(&mut reply)?;
    Ok(reply)
}

pub fn parse_event_line(line: &str) -> Option<SplitEvent> {
    let (name, payload) = line.trim().split_once(">>")?;
    if name == "hyprsplit" {
        return parse_hyprsplit_payload(payload);
    }
    Some(SplitEvent::Raw {
        name: name.to_string(),
        payload: payload.to_string(),
    })
}

fn parse_hyprsplit_payload(payload: &str) -> Option<SplitEvent> {
    let mut parts = payload.splitn(5, ',');
    let reason = parts.next()?.to_string();
    let monitor = parts.next()?.to_string();
    let slot = parts.next()?.parse().ok()?;
    let active_local = parts.next()?.parse().ok()?;
    let active_global = parts.next()?.parse().ok()?;
    Some(SplitEvent::Changed {
        reason,
        monitor,
        slot,
        active_local,
        active_global,
    })
}

pub struct EventStream {
    reader: BufReader<UnixStream>,
    line: String,
}

impl EventStream {
    pub fn connect() -> Result<Self, ClientError> {
        let path = event_socket_path()?;
        let stream = UnixStream::connect(path)?;
        Ok(Self {
            reader: BufReader::new(stream),
            line: String::with_capacity(128),
        })
    }
}

impl Iterator for EventStream {
    type Item = SplitEvent;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            self.line.clear();
            let read = self.reader.read_line(&mut self.line).ok()?;
            if read == 0 {
                return None;
            }
            if let Some(ev) = parse_event_line(&self.line) {
                return Some(ev);
            }
        }
    }
}
