# hyprsplit-rs

Per-monitor split workspaces plugin for Hyprland 0.57+, inspired by
`split-monitor-workspaces` and written in Rust with a small C++23 bridge.

Each monitor gets its own contiguous block of `count` global workspace IDs
(`slot * count + 1 ..= (slot + 1) * count`), matching `daleph-bar`'s slot layout.
Zero external Cargo dependencies are required, so builds stay fast and work offline.

## Install with hyprpm

On Arch Linux, `hyprpm` is packaged separately from Hyprland 0.57+:

```sh
sudo pacman -S hyprpm cargo gcc make pkgconf cmake meson cpio
hyprpm update
```

Add the repository (run as your normal user, not `sudo hyprpm`):

```sh
hyprpm add git@github.com:dalmatheo/hyprsplit-rs.git
hyprpm enable hyprsplit
hyprpm reload
```

If you want to build against a local checkout instead:

```sh
hyprpm add /path/to/hyprsplit-rs
hyprpm enable hyprsplit
hyprpm reload
```

For Waybar or CLI scripting, build and install `hyprsplit-ctl` separately:

```sh
make ctl
sudo make install-ctl
```

## Configuration (`hyprland.lua`)

```lua
hl.on("hyprland.start", function()
    hl.exec_cmd("hyprpm reload -n")
end)

hl.config({
    plugin = {
        hyprsplit = {
            count = 5,
            keep_focused = false,
            enable_notifications = false,
            enable_persistent_workspaces = true,
            enable_wrapping = true,
        },
    },
})
```

See [examples/hyprland.lua](examples/hyprland.lua) for a full keybind setup.

## Dispatchers and Lua API

Every Hyprland dispatcher has a matching `hl.plugin.hyprsplit.<name>` function:

| Dispatcher | Lua function | Arguments |
| --- | --- | --- |
| `split-workspace` | `workspace` | `1..=count`, `+N`, `-N`, `next`, `prev`, `r+1`, `r-1`, `empty`, `previous`, `monitor:<name>:<local>` |
| `split-movetoworkspace` | `movetoworkspace` | Same as `split-workspace` |
| `split-movetoworkspacesilent` | `movetoworkspacesilent` | Same as `split-workspace` |
| `split-cycleworkspaces` | `cycleworkspaces` | `+1`, `-1`, `next`, `prev` (default `+1`) |
| `split-changemonitor` | `changemonitor` | `next`, `prev`, `+1`, `-1`, monitor name, or monitor id |
| `split-changemonitorsilent` | `changemonitorsilent` | Same as `split-changemonitor` |
| `split-swapactiveworkspaces` | `swapactiveworkspaces` | Optional target monitor (default `next`) |
| `split-grabroguewindows` | `grabroguewindows` | None |

`hl.plugin.hyprsplit.status()` returns the current JSON state directly in Lua.
The plugin also emits the custom event `hyprsplit.changed` with arguments
`(reason, monitor, slot, active_local, active_global)`.

## IPC and API

### hyprctl

```sh
hyprctl hyprsplit status
hyprctl -j hyprsplit status
hyprctl -j hyprsplit monitor DP-1
hyprctl -j hyprsplit waybar DP-1
hyprctl hyprsplit dispatch workspace 2
```

### Socket2 events

On state changes the plugin posts to `.socket2.sock`:

```text
hyprsplit>><reason>,<monitor>,<slot>,<active_local>,<active_global>
```

### Rust client crate

Add `hyprsplit-client` as a path or git dependency to reuse the types,
IPC helpers, and pure parsers (`parse_state_json`, `parse_monitor_json`,
`parse_event_line`):

```rust
let state = hyprsplit_client::get_state()?;
hyprsplit_client::focus_monitor_workspace("DP-1", 2)?;

for event in hyprsplit_client::subscribe()? {
    println!("{event:?}");
}
```

## Waybar

See [examples/waybar.jsonc](examples/waybar.jsonc). For a specific monitor,
pass `--monitor DP-1`:

```jsonc
{
  "custom/hyprsplit": {
    "exec": "hyprsplit-ctl waybar --monitor DP-1 --follow",
    "return-type": "json"
  }
}
```

## Daleph integration

`daleph-hyprland` can call `hyprsplit_client::parse_state_json` and
`hyprsplit_client::parse_event_line` on its existing async socket streams
without pulling in extra dependencies. Clicking workspace `local` on monitor
`name` maps cleanly to:

```text
hyprsplit dispatch workspace monitor:<name>:<local>
```

## Versioning and releases

The plugin version lives in `[workspace.package]` inside `Cargo.toml` and is
compiled into both `hyprsplit-ctl` and `libhyprsplit.so` via `hs_rust_version()`.
`hyprpm.toml` tracks compatible Hyprland releases through `commit_pins`.

```sh
python3 scripts/version.py check          # verify Cargo.toml, Cargo.lock, bridge.cpp, commit_pins, tags
python3 scripts/version.py bump 0.2.0     # update Cargo.toml and Cargo.lock
python3 scripts/version.py tag            # create annotated vX.Y.Z tag on clean HEAD
python3 scripts/version.py pin            # pin installed Hyprland version.h commit to HEAD
```

Typical release flow:

1. Bump with `python3 scripts/version.py bump X.Y.Z` and commit `Cargo.toml` + `Cargo.lock`.
2. Tag with `python3 scripts/version.py tag` (or `make release-tag`).
3. Pin the matching Hyprland commit with `python3 scripts/version.py pin` (or `make pin`) and commit `hyprpm.toml`.
4. Push commits and tags: `git push && git push --tags`.
