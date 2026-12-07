#!/bin/sh
# is8906g_macos_install_line: runs install.sh against the latest release on a macOS runner with no roundup and no
# herdr-core, then again with a marker in ~/.roundup. Usage: loop/install-line.test.sh
set -eu

root="$(cd "$(dirname "$0")/.." && pwd)"
[ "$(uname -s)" = Darwin ] || { echo "is8906g_macos_install_line runs on macOS only" >&2; exit 1; }
[ ! -e /Applications/roundup.app ] && ! command -v herdr-core >/dev/null || { echo "the runner already has roundup or herdr-core" >&2; exit 1; }

ROUNDUP_NO_OPEN=1 sh "$root/install.sh"
for path in /Applications/roundup.app "$HOME/.local/bin/herdr-core"; do
  [ -e "$path" ] || { echo "$path is missing" >&2; exit 1; }
  if xattr -p com.apple.quarantine "$path" >/dev/null 2>&1; then echo "$path carries com.apple.quarantine" >&2; exit 1; fi
done

want="$(curl -fsSL https://github.com/roundup-app/roundup/releases/download/alpha/latest.json | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["version"])')"
got="$(plutil -extract CFBundleShortVersionString raw -o - /Applications/roundup.app/Contents/Info.plist)"
[ "$got" = "$want" ] || { echo "the App is $got, latest.json names $want" >&2; exit 1; }

mkdir -p "$HOME/.roundup"
echo marker >"$HOME/.roundup/install-line-marker"
ROUNDUP_NO_OPEN=1 sh "$root/install.sh"
[ "$(cat "$HOME/.roundup/install-line-marker")" = marker ] || { echo "the second run lost the marker" >&2; exit 1; }
echo "is8906g_macos_install_line: ok"
