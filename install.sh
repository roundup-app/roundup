#!/bin/sh
# Installs roundup Stable on macOS (Apple Silicon).
#   curl -fsSL https://raw.githubusercontent.com/roundup-app/roundup/main/install.sh | sh
# ROUNDUP_DIR     install folder (default: $HOME/Applications)
# ROUNDUP_NO_OPEN set to 1 to skip opening the App
set -eu

feed="https://github.com/roundup-app/roundup/releases/download/alpha/latest.json"
dir="${ROUNDUP_DIR:-$HOME/Applications}"

die() {
  printf 'roundup install: %s\n' "$1" >&2
  exit 1
}

[ "$(uname -s)" = "Darwin" ] && [ "$(uname -m)" = "arm64" ] ||
  die "roundup needs macOS on Apple Silicon."

if ! command -v herdr-core >/dev/null 2>&1; then
  printf 'Installing herdr-core...\n'
  curl -fsSL https://releases.herdr.dev/core/install.sh | sh
fi

command -v claude >/dev/null 2>&1 ||
  printf 'Warning: claude is not on PATH. Install Claude Code before you use roundup.\n' >&2

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

curl -fsSL "$feed" -o "$tmp/latest.json"
url="$(plutil -extract platforms.darwin-aarch64.url raw -o - "$tmp/latest.json")"
[ -n "$url" ] || die "latest.json names no darwin-aarch64 download."

printf 'Downloading %s\n' "$url"
curl -fsSL "$url" -o "$tmp/roundup.tar.gz"
mkdir "$tmp/out"
tar -xzf "$tmp/roundup.tar.gz" -C "$tmp/out"

set -- "$tmp"/out/*.app
[ -d "$1" ] && [ "$#" -eq 1 ] || die "the download holds no single .app bundle."
app="$(basename "$1")"

mkdir -p "$dir"
rm -rf "${dir:?}/$app"
mv "$1" "$dir/$app"
xattr -dr com.apple.quarantine "$dir/$app" 2>/dev/null || true

version="$(plutil -extract CFBundleShortVersionString raw -o - "$dir/$app/Contents/Info.plist")"
printf 'Installed roundup %s at %s/%s\n' "$version" "$dir" "$app"

[ "${ROUNDUP_NO_OPEN:-}" = "1" ] || open "$dir/$app"
