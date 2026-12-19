mod format;

use hyprsplit_client::{
    dispatch, get_monitor, get_state, get_waybar, subscribe, ClientError, SplitEvent,
};
use std::io::{self, Write};
use std::time::Duration;

const USAGE: &str = "\
usage: hyprsplit-ctl <command> [options]

commands:
  status [--json]                   show split state for all monitors
  monitor <name> [--json]           show state for one monitor
  waybar [--monitor <name>] [--follow]
                                    print Waybar custom-module JSON
  dispatch <action> [arg]           run a split dispatcher
  events                            stream hyprsplit Socket2 events
  -h, --help                        print this help
  -V, --version                     print version
";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(msg) = run(&args) {
        eprintln!("hyprsplit-ctl: {msg}");
        std::process::exit(1);
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let Some(cmd) = args.first() else {
        print!("{USAGE}");
        return Ok(());
    };
    let rest = &args[1..];
    match cmd.as_str() {
        "status" => cmd_status(rest),
        "monitor" => cmd_monitor(rest),
        "waybar" => cmd_waybar(rest),
        "dispatch" => cmd_dispatch(rest),
        "events" => cmd_events(),
        "-h" | "--help" | "help" => {
            print!("{USAGE}");
            Ok(())
        }
        "-V" | "--version" => {
            println!("hyprsplit-ctl {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        other => Err(format!("unknown command: {other}\n{USAGE}")),
    }
}

fn cmd_status(args: &[String]) -> Result<(), String> {
    let json = has_flag(args, "--json");
    let state = get_state().map_err(err_msg)?;
    if json {
        println!("{}", format::format_state_json(&state));
    } else {
        print!("{}", format::format_state_text(&state));
    }
    Ok(())
}

fn cmd_monitor(args: &[String]) -> Result<(), String> {
    let json = has_flag(args, "--json");
    let name = args
        .iter()
        .find(|a| !a.starts_with('-'))
        .ok_or_else(|| "missing monitor name".to_string())?;
    let mon = get_monitor(name).map_err(err_msg)?;
    if json {
        println!("{}", format::format_monitor_json(&mon));
    } else {
        println!("{}", format::format_monitor_text(&mon));
    }
    Ok(())
}

fn cmd_waybar(args: &[String]) -> Result<(), String> {
    let (monitor, follow) = parse_waybar_args(args)?;
    let line = get_waybar(monitor.as_deref()).map_err(err_msg)?;
    write_line_flushed(&line)?;
    if !follow {
        return Ok(());
    }
    follow_waybar(monitor.as_deref())
}

fn parse_waybar_args(args: &[String]) -> Result<(Option<String>, bool), String> {
    let mut monitor = None;
    let mut follow = false;
    let mut idx = 0;
    while idx < args.len() {
        match args[idx].as_str() {
            "--follow" | "-f" => follow = true,
            "--monitor" | "-m" => {
                let value = args
                    .get(idx + 1)
                    .ok_or_else(|| "missing value for --monitor".to_string())?;
                monitor = Some(value.clone());
                idx += 1;
            }
            other => return Err(format!("unknown option: {other}")),
        }
        idx += 1;
    }
    Ok((monitor, follow))
}

fn follow_waybar(monitor: Option<&str>) -> Result<(), String> {
    loop {
        match subscribe() {
            Ok(stream) => drain_waybar_events(stream, monitor)?,
            Err(err) => {
                eprintln!("hyprsplit-ctl: {err}");
                std::thread::sleep(Duration::from_secs(1));
            }
        }
    }
}

fn drain_waybar_events(
    stream: impl Iterator<Item = SplitEvent>,
    monitor: Option<&str>,
) -> Result<(), String> {
    for ev in stream {
        if !should_refresh_waybar(&ev) {
            continue;
        }
        if let Ok(line) = get_waybar(monitor) {
            write_line_flushed(&line)?;
        }
    }
    Ok(())
}

fn should_refresh_waybar(ev: &SplitEvent) -> bool {
    match ev {
        SplitEvent::Changed { .. } => true,
        SplitEvent::Raw { name, .. } => matches!(
            name.as_str(),
            "workspace"
                | "workspacev2"
                | "focusedmon"
                | "focusedmonv2"
                | "monitoradded"
                | "monitoraddedv2"
                | "monitorremoved"
                | "monitorremovedv2"
                | "openwindow"
                | "closewindow"
                | "movewindow"
                | "movewindowv2"
                | "urgent"
        ),
    }
}

fn cmd_dispatch(args: &[String]) -> Result<(), String> {
    let action = args
        .first()
        .ok_or_else(|| "missing dispatcher name".to_string())?;
    let normalized = format::normalize_action(action);
    let arg = if args.len() > 1 {
        args[1..].join(" ")
    } else {
        String::new()
    };
    dispatch(normalized, &arg).map_err(err_msg)
}

fn cmd_events() -> Result<(), String> {
    let stream = subscribe().map_err(err_msg)?;
    for ev in stream {
        if let SplitEvent::Changed {
            reason,
            monitor,
            slot,
            active_local,
            active_global,
        } = ev
        {
            let line = format!("{reason},{monitor},{slot},{active_local},{active_global}");
            write_line_flushed(&line)?;
        }
    }
    Ok(())
}

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

fn write_line_flushed(line: &str) -> Result<(), String> {
    let mut out = io::stdout().lock();
    writeln!(out, "{line}").map_err(|e| e.to_string())?;
    out.flush().map_err(|e| e.to_string())
}

fn err_msg(err: ClientError) -> String {
    err.to_string()
}
