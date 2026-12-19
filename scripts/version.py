#!/usr/bin/env python3
"""Manage workspace version, release tags, and hyprpm commit_pins."""

import argparse
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
CARGO_TOML = ROOT / "Cargo.toml"
CARGO_LOCK = ROOT / "Cargo.lock"
BRIDGE_CPP = ROOT / "crates" / "hyprsplit-plugin" / "cpp" / "bridge.cpp"
HYPRPM_TOML = ROOT / "hyprpm.toml"
HYPRLAND_VERSION_H = pathlib.Path("/usr/include/hyprland/src/version.h")

WORKSPACE_CRATES = (
    "hyprsplit-core",
    "hyprsplit-plugin",
    "hyprsplit-client",
    "hyprsplit-ctl",
)
SEMVER_RE = re.compile(r"^\d+\.\d+\.\d+$")
HEX40_RE = re.compile(r"^[0-9a-f]{40}$")
PIN_RE = re.compile(r'^\s*\[\s*"([0-9a-f]+)"\s*,\s*"([0-9a-f]+)"\s*\],?\s*(#.*)?$')


def run_git(*args: str, check: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["git", "-C", str(ROOT), *args],
        text=True,
        capture_output=True,
        check=check,
    )


def read_workspace_version() -> str:
    text = CARGO_TOML.read_text(encoding="utf-8")
    m = re.search(
        r'\[workspace\.package\][^\[]*?^version\s*=\s*"([^"]+)"',
        text,
        re.M | re.S,
    )
    if not m:
        raise SystemExit("error: could not find [workspace.package] version in Cargo.toml")
    return m.group(1)


def read_lock_versions() -> dict[str, str]:
    text = CARGO_LOCK.read_text(encoding="utf-8")
    versions: dict[str, str] = {}
    for block in text.split("[[package]]")[1:]:
        name_m = re.search(r'^name\s*=\s*"([^"]+)"', block, re.M)
        ver_m = re.search(r'^version\s*=\s*"([^"]+)"', block, re.M)
        if name_m and ver_m:
            versions[name_m.group(1)] = ver_m.group(1)
    return versions


def parse_commit_pins() -> list[tuple[str, str, str]]:
    text = HYPRPM_TOML.read_text(encoding="utf-8")
    m = re.search(r"^commit_pins\s*=\s*\[(.*?)^\]", text, re.M | re.S)
    if not m:
        return []
    pins: list[tuple[str, str, str]] = []
    for line in m.group(1).splitlines():
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        pm = PIN_RE.match(line)
        if not pm:
            raise SystemExit(f"error: malformed commit_pins line: {line}")
        pins.append((pm.group(1), pm.group(2), (pm.group(3) or "").strip()))
    return pins


def write_commit_pins(pins: list[tuple[str, str, str]]) -> None:
    text = HYPRPM_TOML.read_text(encoding="utf-8")
    lines = ["commit_pins = ["]
    for idx, (hl_hash, plugin_hash, comment) in enumerate(pins):
        comma = "," if idx + 1 < len(pins) else ""
        suffix = f" {comment}" if comment else ""
        lines.append(f'    ["{hl_hash}", "{plugin_hash}"]{comma}{suffix}')
    lines.append("]")
    replacement = "\n".join(lines)
    updated, count = re.subn(
        r"^commit_pins\s*=\s*\[.*?^\]",
        replacement,
        text,
        count=1,
        flags=re.M | re.S,
    )
    if count != 1:
        raise SystemExit("error: could not find commit_pins array in hyprpm.toml")
    HYPRPM_TOML.write_text(updated, encoding="utf-8")


def read_installed_hyprland() -> tuple[str, str]:
    if not HYPRLAND_VERSION_H.exists():
        raise SystemExit(f"error: {HYPRLAND_VERSION_H} not found; pass --hyprland")
    text = HYPRLAND_VERSION_H.read_text(encoding="utf-8")
    hash_m = re.search(r'#define\s+GIT_COMMIT_HASH\s+"([0-9a-f]{40})"', text)
    tag_m = re.search(r'#define\s+GIT_TAG\s+"([^"]+)"', text)
    if not hash_m:
        raise SystemExit(f"error: GIT_COMMIT_HASH missing in {HYPRLAND_VERSION_H}")
    return hash_m.group(1), tag_m.group(1) if tag_m else ""


def check_consistency(version: str) -> list[str]:
    errors: list[str] = []
    if not SEMVER_RE.match(version):
        errors.append(f"Cargo.toml: invalid semver {version}")
    lock_versions = read_lock_versions()
    for crate in WORKSPACE_CRATES:
        got = lock_versions.get(crate)
        if got != version:
            errors.append(f"Cargo.lock: {crate}={got} (expected {version})")
    bridge = BRIDGE_CPP.read_text(encoding="utf-8")
    if "hs_rust_version()" not in bridge:
        errors.append("bridge.cpp: missing hs_rust_version() call in pluginInit")
    return errors


def check_pins() -> tuple[int, list[str]]:
    errors: list[str] = []
    pins = parse_commit_pins()
    for hl_hash, plugin_hash, _ in pins:
        if not HEX40_RE.match(hl_hash):
            errors.append(f"hyprpm.toml: invalid hyprland hash {hl_hash}")
        if not HEX40_RE.match(plugin_hash):
            errors.append(f"hyprpm.toml: invalid plugin hash {plugin_hash}")
            continue
        res = run_git("cat-file", "-e", f"{plugin_hash}^{{commit}}", check=False)
        if res.returncode != 0:
            errors.append(f"hyprpm.toml: plugin commit {plugin_hash} not found in git")
    return len(pins), errors


def cmd_check(_args: argparse.Namespace) -> int:
    version = read_workspace_version()
    errors = check_consistency(version)
    pin_count, pin_errors = check_pins()
    errors.extend(pin_errors)
    if errors:
        print("\n".join(errors), file=sys.stderr)
        return 1

    tags = run_git("tag", "-l", "v*", "--sort=-v:refname").stdout.splitlines()
    latest = tags[0] if tags else "none"
    target = f"v{version}"
    if target not in tags:
        status = f"READY_TO_TAG: {target} (latest tag: {latest})"
    else:
        head = run_git("rev-parse", "HEAD").stdout.strip()
        tagged = run_git("rev-list", "-n", "1", target).stdout.strip()
        if head == tagged:
            status = f"TAGGED: {target} is on HEAD"
        else:
            status = f"TAG_EXISTS_NOT_ON_HEAD: {target} (latest tag: {latest})"

    print(f"version={version} pins={pin_count} latest_tag={latest} -> {status}")
    return 0


def cmd_bump(args: argparse.Namespace) -> int:
    new_ver = args.version.removeprefix("v")
    if not SEMVER_RE.match(new_ver):
        raise SystemExit(f"error: version must match X.Y.Z, got {args.version}")
    text = CARGO_TOML.read_text(encoding="utf-8")
    updated, count = re.subn(
        r'(\[workspace\.package\][^\[]*?^version\s*=\s*")([^"]+)(")',
        rf"\g<1>{new_ver}\g<3>",
        text,
        count=1,
        flags=re.M | re.S,
    )
    if count != 1:
        raise SystemExit("error: could not update [workspace.package] version")
    CARGO_TOML.write_text(updated, encoding="utf-8")
    subprocess.run(["cargo", "check", "--workspace", "--offline"], cwd=ROOT, check=True)
    print(f"bumped workspace version to {new_ver} and synced Cargo.lock")
    return 0


def cmd_tag(_args: argparse.Namespace) -> int:
    version = read_workspace_version()
    errors = check_consistency(version)
    if errors:
        raise SystemExit("\n".join(errors))
    dirty = run_git("status", "--porcelain", "--untracked-files=no").stdout.strip()
    if dirty:
        raise SystemExit("error: tracked working tree has uncommitted changes")
    tag = f"v{version}"
    existing = run_git("tag", "-l", tag).stdout.strip()
    if existing:
        raise SystemExit(f"error: tag {tag} already exists")
    run_git("tag", "-a", tag, "-m", f"Release {tag}")
    print(f"created tag {tag}")
    return 0


def cmd_pin(args: argparse.Namespace) -> int:
    if args.hyprland:
        hl_hash = args.hyprland.strip()
        hl_tag = (args.hyprland_tag or "").strip()
    else:
        hl_hash, detected_tag = read_installed_hyprland()
        hl_tag = (args.hyprland_tag or detected_tag).strip()
    if not HEX40_RE.match(hl_hash):
        raise SystemExit(f"error: invalid hyprland commit hash: {hl_hash}")
    plugin_hash = run_git("rev-parse", f"{args.plugin}^{{commit}}").stdout.strip()
    comment = f"# {hl_tag}" if hl_tag else ""

    pins = parse_commit_pins()
    for idx, (existing_hl, _, existing_comment) in enumerate(pins):
        if existing_hl == hl_hash:
            pins[idx] = (hl_hash, plugin_hash, comment or existing_comment)
            break
    else:
        pins.append((hl_hash, plugin_hash, comment))
    write_commit_pins(pins)
    label = f" ({hl_tag})" if hl_tag else ""
    print(f"pinned Hyprland {hl_hash[:12]}{label} -> {plugin_hash[:12]}")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)

    p_check = sub.add_parser("check", help="verify version consistency and pins")
    p_check.set_defaults(func=cmd_check)

    p_bump = sub.add_parser("bump", help="bump Cargo.toml and Cargo.lock version")
    p_bump.add_argument("version", help="new version (X.Y.Z)")
    p_bump.set_defaults(func=cmd_bump)

    p_tag = sub.add_parser("tag", help="create annotated vX.Y.Z release tag")
    p_tag.set_defaults(func=cmd_tag)

    p_pin = sub.add_parser("pin", help="pin a Hyprland commit in hyprpm.toml")
    p_pin.add_argument("--hyprland", help="40-char Hyprland commit hash")
    p_pin.add_argument("--hyprland-tag", help="label comment, e.g. v0.57.2")
    p_pin.add_argument("--plugin", default="HEAD", help="plugin git revision (default HEAD)")
    p_pin.set_defaults(func=cmd_pin)

    args = parser.parse_args()
    return args.func(args)


if __name__ == "__main__":
    raise SystemExit(main())
