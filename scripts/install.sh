#!/bin/sh
# Per-user install. Fetch the complete script before executing it.
set -eu
umask 077
tag=v0.9.0-rc.14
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
chmod 700 "$root"
tmp=$(mktemp -d "$root/stage.XXXXXXXX")
trap 'rm -rf "$tmp"' EXIT INT TERM HUP
cd "$tmp"
mkdir package
fetch() {
    curl --proto '=https' --proto-redir '=https' --tlsv1.2 -fsSL "$base/$1" -o "$1"
}
fetch SHA256SUMS
verify_attestation() {
    if [ "${FART_VERIFY_ATTESTATION:-0}" = "1" ]; then
        command -v gh >/dev/null || { echo "gh CLI required when FART_VERIFY_ATTESTATION=1" >&2; exit 1; }
        gh attestation verify "$1" --repo blisspixel/fartapp \
            --signer-workflow blisspixel/fartapp/.github/workflows/release.yml \
            --source-ref refs/heads/main \
            --deny-self-hosted-runners >/dev/null
    fi
}
verify_attestation SHA256SUMS
unpack() {
    fetch "$1"
    expected=$(awk -v file="$1" '$2 == file {print $1}' SHA256SUMS)
    if [ -z "$expected" ]; then echo "Bad checksum for $1" >&2; exit 1; fi
    if command -v sha256sum >/dev/null; then hash=$(sha256sum "$1")
    else hash=$(shasum -a 256 "$1"); fi
    if [ "${hash%% *}" != "$expected" ]; then echo "Bad checksum for $1" >&2; exit 1; fi
    verify_attestation "$1"
    # Pre-extraction Zip-Slip, Zip-Symlink-Slip, and 512 MiB extraction-cap inspection (aborts under set -e if unzip -Z fails).
    names=$(unzip -Z -1 "$1")
    modes=$(unzip -Z -l "$1")
    if printf '%s\n' "$names" | grep -Eq '(^/|\\|(^|/)\.\.(/|$))'; then
        echo "Unsafe path in archive $1" >&2
        exit 1
    fi
    if printf '%s\n' "$modes" | grep -Eq '^[lcbsp]'; then
        echo "Refused symlink or special file inside archive $1" >&2
        exit 1
    fi
    declared_bytes=$(printf '%s\n' "$modes" | awk 'NR > 2 && /^[a-z-]/ { sum += $4 } END { printf "%.0f\n", sum + 0 }')
    if [ "$declared_bytes" -gt 536870912 ]; then
        echo "Archive $1 exceeds 512 MiB uncompressed size limit" >&2
        exit 1
    fi
    unzip -q "$1" -d "package/$2"
    actual_kib=$(du -sk "package/$2" | awk '{print $1}')
    if [ "$actual_kib" -gt 524288 ]; then
        echo "Extracted archive $1 exceeds 512 MiB size limit" >&2
        exit 1
    fi
    if [ -n "$(find "package/$2" -type l)" ]; then
        echo "Refused symlink inside archive $1" >&2
        exit 1
    fi
}
unpack "fartapp-$tag-$target.zip" cli
unpack "fart-lab-$tag-$desktop.zip" desktop
test -f package/cli/fart && test ! -L package/cli/fart && test -x package/cli/fart || exit 1
if [ "$desktop" = macos-universal ]; then
    test -f "package/desktop/$app/Contents/MacOS/F.A.R.T. Lab" && test ! -L "package/desktop/$app/Contents/MacOS/F.A.R.T. Lab" && test -x "package/desktop/$app/Contents/MacOS/F.A.R.T. Lab"
else
    test -f "package/desktop/$app" && test ! -L "package/desktop/$app" && test -x "package/desktop/$app"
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
if [ "$desktop" = macos-universal ]; then
    mkdir -p "$HOME/Applications"
    link "$dest/desktop/$app" "$HOME/Applications/$app"
    echo "Open $dest/desktop/$app"
else
    link "$dest/desktop/$app" "$bin/fart-lab"
    echo "Launch $dest/desktop/$app"
fi
echo "Terminal lab: \"$dest/cli/fart\" tui --live"
