#!/bin/sh
# Build on a system with webkit2gtk4.1-devel and gtk3-devel installed.
set -eu
cd "$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
exec cargo build --release "$@"
