#!/usr/bin/env bash
# Assemble « Mars Clock.app » (universelle Apple Silicon + Intel) et son .zip.
#
# Prérequis (sur un Mac) :
#   rustup target add aarch64-apple-darwin x86_64-apple-darwin
#   cargo build --release --target aarch64-apple-darwin
#   cargo build --release --target x86_64-apple-darwin
#   packaging/macos/bundle.sh
#
# Résultat : dist/Mars Clock.app et dist/mars-clock-<version>-macos-universal.zip
# L'app n'a qu'une signature « ad hoc » : sans certificat Apple Developer ID,
# macOS demande une autorisation au premier lancement (voir README).
set -euo pipefail
cd "$(dirname "$0")/../.."

VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
HOST=$(rustc -vV | sed -n 's/^host: //p')
OUT=dist
APP="$OUT/Mars Clock.app"

rm -rf "$APP" "$OUT/AppIcon.iconset"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

lipo -create -output "$APP/Contents/MacOS/mars-clock" \
    target/aarch64-apple-darwin/release/mars-clock \
    target/x86_64-apple-darwin/release/mars-clock

cargo run --release --locked --target "$HOST" --example iconset -- "$OUT/AppIcon.iconset"
iconutil -c icns -o "$APP/Contents/Resources/AppIcon.icns" "$OUT/AppIcon.iconset"

# Avis de licence, à fournir avec chaque copie.
cp LICENSE THIRD-PARTY-LICENSES.txt "$APP/Contents/Resources/"

cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>Mars Clock</string>
    <key>CFBundleDisplayName</key><string>Mars Clock</string>
    <key>CFBundleIdentifier</key><string>io.github.loll31.mars-clock</string>
    <key>CFBundleExecutable</key><string>mars-clock</string>
    <key>CFBundleIconFile</key><string>AppIcon</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundleVersion</key><string>$VERSION</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <!-- Pas d'icône dans le Dock : l'horloge vit dans la barre des menus. -->
    <key>LSUIElement</key><true/>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSHumanReadableCopyright</key><string>© 2026 Laurent JR</string>
</dict>
</plist>
EOF

codesign --force --deep --sign - "$APP"
rm -f "$OUT/mars-clock-$VERSION-macos-universal.zip"
ditto -c -k --keepParent "$APP" "$OUT/mars-clock-$VERSION-macos-universal.zip"
echo "$OUT/mars-clock-$VERSION-macos-universal.zip"
