#!/bin/sh
# Per-user install. Fetch the complete script before executing it.
set -eu
umask 077
tag=v0.9.0-rc.6
base="https://github.com/blisspixel/fartapp/releases/download/$tag"
case "$(uname -m)" in
    x86_64|amd64) cpu=x86_64 ;;
    arm64|aarch64) cpu=aarch64 ;;
    *) echo "Unsupported processor" >&2; exit 1 ;;
esac
case "$(uname -s)" in
    Darwin) target=$cpu-apple-darwin; desktop=macos-universal; app='F.A.R.T. Lab.app' ;;
    Linux)
        target=$cpu-unknown-linux-gnu
        if [ "$cpu" = aarch64 ]; then desktop=linux-arm64; app=Lab.arm64
        else desktop=linux-x86_64; app=Lab.x86_64; fi ;;
    *) echo "Use install.ps1 on Windows" >&2; exit 1 ;;
esac
root="$HOME/.local/share/fart-lab"
dest="$root/$tag"
bin="$HOME/.local/bin"
mkdir -p "$root" "$bin"
tmp=$(mktemp -d "$root/stage.XXXXXXXX")
trap 'rm -rf "$tmp"' EXIT
cd "$tmp"
mkdir package
fetch() {
    curl --proto '=https' --proto-redir '=https' -fsSL "$base/$1" -o "$1"
}
fetch SHA256SUMS
unpack() {
    fetch "$1"
    expected=$(awk -v file="$1" '$2 == file {print $1}' SHA256SUMS)
    if command -v sha256sum >/dev/null; then hash=$(sha256sum "$1")
    else hash=$(shasum -a 256 "$1"); fi
    if [ "${hash%% *}" != "$expected" ]; then echo "Bad checksum for $1" >&2; exit 1; fi
    unzip -q "$1" -d "package/$2"
}
unpack "fartapp-$tag-$target.zip" cli
unpack "fart-lab-$tag-$desktop.zip" desktop
test -x package/cli/fart && test -x package/cli/fartapp || exit 1
if [ "$desktop" = macos-universal ]; then
    test -x "package/desktop/$app/Contents/MacOS/F.A.R.T. Lab"
else
    test -x "package/desktop/$app"
fi
if [ -e "$dest" ] || [ -L "$dest" ]; then
    echo "Already present at $dest. Move it aside before reinstalling." >&2
    exit 1
fi
mv package "$dest"
link() {
    if [ -e "$2" ] || [ -L "$2" ]; then
        echo "Kept existing $2. New copy at $1"
    else
        ln -s "$1" "$2"
    fi
}
link "$dest/cli/fart" "$bin/fart"
link "$dest/cli/fartapp" "$bin/fartapp"
if [ "$desktop" = macos-universal ]; then
    mkdir -p "$HOME/Applications"
    link "$dest/desktop/$app" "$HOME/Applications/$app"
    echo "Open $dest/desktop/$app"
else
    link "$dest/desktop/$app" "$bin/fart-lab"
    echo "Launch $dest/desktop/$app"
fi
echo "Terminal lab: \"$dest/cli/fart\" tui --live"
