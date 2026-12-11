#!/bin/sh
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
PREFIX=${PREFIX:-"$HOME/.local"}
BIN=${1:-}
if [ -z "$BIN" ]; then
    if [ -x "$ROOT/target/release/dsh-desktop" ]; then
        BIN="$ROOT/target/release/dsh-desktop"
    else
        BIN="$ROOT/dsh-desktop"
    fi
fi
if [ ! -x "$BIN" ]; then
    echo "找不到可执行文件：$BIN，请先运行 cargo build --release" >&2
    exit 1
fi
ICON_DIR="$PREFIX/share/icons/hicolor/scalable/apps"
APP_DIR="$PREFIX/share/applications"
install -d "$PREFIX/bin" "$ICON_DIR" "$APP_DIR"
install -m 755 "$BIN" "$PREFIX/bin/dsh-desktop"
install -m 644 "$ROOT/assets/dsh-desktop.svg" "$ICON_DIR/dsh-desktop.svg"
sed "s|@EXEC@|$PREFIX/bin/dsh-desktop|g" "$ROOT/assets/dsh-desktop.desktop.in" > "$APP_DIR/dsh-desktop.desktop"
chmod 644 "$APP_DIR/dsh-desktop.desktop"
if command -v update-desktop-database >/dev/null 2>&1; then update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true; fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then gtk-update-icon-cache -f -t "$PREFIX/share/icons/hicolor" >/dev/null 2>&1 || true; fi
echo "已安装："
echo "  $PREFIX/bin/dsh-desktop"
echo "  $APP_DIR/dsh-desktop.desktop"
