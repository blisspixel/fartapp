#!/usr/bin/env bash
# Install the real desktop archive alongside a minimal CLI fixture in a fresh home.
set -euo pipefail
fixture=$(mktemp -d)
trap 'rm -rf "$fixture"' EXIT
export HOME="$fixture/test account" fixture
case $(uname -m) in arm64|aarch64) cpu=aarch64 ;; *) cpu=x86_64 ;; esac
case $(uname -s) in
    Darwin) target="$cpu-apple-darwin" ;;
    Linux) target="$cpu-unknown-linux-gnu" ;;
esac
desktop=(fart-lab-*-"$TARGET".zip)
tag=${desktop[0]#fart-lab-}
tag=${tag%-"$TARGET".zip}
cp "${desktop[0]}" "$fixture"
(
    cd "$fixture"
    if [ -n "${FART_REAL_BIN:-}" ] && [ -x "$FART_REAL_BIN" ]; then
        cp "$FART_REAL_BIN" fart
    else
        touch fart
    fi
    chmod +x fart
    zip -q "fartapp-$tag-$target.zip" fart
    cat >curl <<'SH'
#!/bin/sh
for arg do
    case "$arg" in https://*) file=${arg##*/} ;; esac
done
cp "$fixture/$file" "$file"
SH
    chmod +x curl
    echo invalid >SHA256SUMS
)
export PATH="$fixture:$PATH"
if sh scripts/install.sh >"$fixture/output" 2>&1; then exit 1; fi
grep -q 'Bad checksum' "$fixture/output"
(cd "$fixture"; shasum -a 256 ./*.zip | sed 's|  \./|  |' >SHA256SUMS)
sh scripts/install.sh
test -x "$HOME/.local/bin/fart"
export FART_BIN="$HOME/.local/bin/fart"
python scripts/smoke_desktop.py "$HOME/.local/share/fart-lab/$tag/desktop/$BINARY"
