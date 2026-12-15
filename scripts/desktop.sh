#!/usr/bin/env bash
# Build from the repository root on Linux. Keep the editor and templates isolated.
set -euo pipefail
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT INT TERM HUP
export XDG_DATA_HOME="$tmp/data"
templates="$XDG_DATA_HOME/godot/export_templates/4.8.stable"
mkdir -p "$templates" dist
download() {
    curl --proto '=https' --proto-redir '=https' --tlsv1.2 -fsSL --retry 3 "https://github.com/godotengine/godot/releases/download/4.8-stable/Godot_v4.8-stable_$1" -o "$tmp/$1"
    echo "$2  $tmp/$1" | sha256sum -c -
}
download linux.x86_64.zip df6cc1aa1dab73ae61bfe9607a4cbcd8e9d8312f1c2792bc7234c2c3bb3b8893
download export_templates.tpz b8469c093e25fab3b78c8e3e12474cd962550116ba363eac7bb83adc9c730c78
unzip -jq "$tmp/linux.x86_64.zip" -d "$tmp"
unzip -jq "$tmp/export_templates.tpz" 'templates/linux_release.*64' 'templates/windows_release_x86_64*' 'templates/macos.zip' 'templates/version.txt' -d "$templates"
chmod +x "$templates"/linux_release.*
godot() {
    "$tmp/Godot_v4.8-stable_linux.x86_64" --headless --path native/godot "$@"
}
cargo build --locked --release --bin fart
python3 scripts/prepare_desktop.py target/release/fart
godot --editor --import
godot --script "$PWD/scripts/notices.gd" >"$tmp/NOTICES.txt"
grep -q 'Godot Engine contributors' "$tmp/NOTICES.txt"
cp LICENSE "$tmp"
godot --export-release Linux "$tmp/Lab.x86_64"
godot --export-release 'Linux ARM' "$tmp/Lab.arm64"
godot --export-release Windows "$tmp/Lab.exe"
godot --export-release macOS "$tmp/Lab.zip"
python3 scripts/package_desktop.py "$tmp"
