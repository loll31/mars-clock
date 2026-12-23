#!/usr/bin/env bash
# Assemble l'archive Linux à partir de l'exécutable déjà compilé :
#   packaging/linux/archive.sh target/x86_64-unknown-linux-gnu/release/mars-clock
# Résultat : dist/mars-clock-<version>-linux-x86_64.tar.gz
set -euo pipefail
BIN=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
cd "$(dirname "$0")/../.."

VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
DIR="$WORK/mars-clock-$VERSION"
mkdir -p "$DIR" dist

install -m 755 "$BIN" "$DIR/mars-clock"
install -m 755 packaging/linux/installer.sh "$DIR/installer.sh"
install -m 644 LICENSE THIRD-PARTY-LICENSES.txt "$DIR/"
rustc --edition 2021 -o "$WORK/iconset" examples/iconset.rs
"$WORK/iconset" "$WORK/icones"
install -m 644 "$WORK/icones/icon_256x256.png" "$DIR/mars-clock.png"

OUT="dist/mars-clock-$VERSION-linux-x86_64.tar.gz"
COPYFILE_DISABLE=1 tar --no-xattrs -C "$WORK" -czf "$OUT" "mars-clock-$VERSION"
echo "$OUT"
