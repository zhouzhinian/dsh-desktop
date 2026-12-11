#!/bin/sh
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
TOP="$ROOT/rpmbuild"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)
SPEC="$ROOT/packaging/rpm/dsh-desktop.spec"
rm -rf "$TOP"
mkdir -p "$TOP"/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS}
cp "$ROOT/target/release/dsh-desktop" "$TOP/SOURCES/dsh-desktop"
# Binary builds in this development sandbox carry a RUNPATH into the local
# sysroot/toolchain. Strip it for the distribution package.
PATCHELF_BIN=${PATCHELF:-}
if [ -z "$PATCHELF_BIN" ] && command -v patchelf >/dev/null 2>&1; then
    PATCHELF_BIN=$(command -v patchelf)
fi
if [ -n "$PATCHELF_BIN" ] && [ -x "$PATCHELF_BIN" ]; then
    "$PATCHELF_BIN" --remove-rpath "$TOP/SOURCES/dsh-desktop"
fi
cp "$ROOT/assets/dsh-desktop.desktop.in" "$TOP/SOURCES/dsh-desktop.desktop.in"
cp "$ROOT/assets/dsh-desktop.svg" "$TOP/SOURCES/dsh-desktop.svg"
cp "$ROOT/LICENSE" "$TOP/SOURCES/LICENSE"
cp "$ROOT/README.md" "$TOP/SOURCES/README.md"
rpmbuild \
  --define "_topdir $TOP" \
  --define "_builddir $TOP/BUILD" \
  --define "_buildrootdir $TOP/BUILDROOT" \
  --define "_rpmdir $TOP/RPMS" \
  --define "_srcrpmdir $TOP/SRPMS" \
  --define "_specdir $TOP/SPECS" \
  --define "_sourcedir $TOP/SOURCES" \
  --define "_tmppath $TOP/tmp" \
  -bb "$SPEC"
find "$TOP/RPMS" -name '*.rpm' -print
