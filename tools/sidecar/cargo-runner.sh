#!/usr/bin/env bash
# `tauri build --runner`: tauri asks for `cargo build` of the desktop package alone, which unifies features differently
# from the sidecar build and recompiles every dependency. Run the App's one build instead, so it finds everything built.
set -euo pipefail
exec just app-bundle-binaries
