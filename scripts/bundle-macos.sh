#!/bin/zsh
# Assemble a macOS .app bundle (and optionally a .dmg) without the tauri CLI.
# Usage: scripts/bundle-macos.sh [--dmg]
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN="$ROOT/src-tauri/target/release/hugokit-rs"
APP="$ROOT/dist/HugoKit RS.app"
VERSION="0.1.0"

if [ ! -x "$BIN" ]; then
  echo "release binary missing — run: (cd \"$ROOT/src-tauri\" && cargo build --release)" >&2
  exit 1
fi

rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/hugokit-rs"
cp "$ROOT/src-tauri/icons/icon.icns" "$APP/Contents/Resources/icon.icns"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleName</key>
	<string>HugoKit RS</string>
	<key>CFBundleDisplayName</key>
	<string>HugoKit RS</string>
	<key>CFBundleIdentifier</key>
	<string>com.hugokit.rs</string>
	<key>CFBundleExecutable</key>
	<string>hugokit-rs</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>${VERSION}</string>
	<key>CFBundleVersion</key>
	<string>1</string>
	<key>CFBundleIconFile</key>
	<string>icon.icns</string>
	<key>CFBundleInfoDictionaryVersion</key>
	<string>6.0</string>
	<key>LSMinimumSystemVersion</key>
	<string>13.0</string>
	<key>LSApplicationCategoryType</key>
	<string>public.app-category.developer-tools</string>
	<key>NSHighResolutionCapable</key>
	<true/>
	<!-- The Split preview and Template Preview load the local Hugo server in an iframe. -->
	<key>NSAppTransportSecurity</key>
	<dict>
		<key>NSAllowsLocalNetworking</key>
		<true/>
		<key>NSExceptionDomains</key>
		<dict>
			<key>localhost</key>
			<dict>
				<key>NSExceptionAllowsInsecureHTTPLoads</key>
				<true/>
			</dict>
			<key>127.0.0.1</key>
			<dict>
				<key>NSExceptionAllowsInsecureHTTPLoads</key>
				<true/>
			</dict>
		</dict>
	</dict>
	<key>NSPrincipalClass</key>
	<string>NSApplication</string>
	<key>CFBundleURLTypes</key>
	<array>
		<dict>
			<key>CFBundleURLName</key>
			<string>com.hugokit.rs</string>
			<key>CFBundleURLSchemes</key>
			<array>
				<string>hugokit-rs</string>
			</array>
		</dict>
	</array>
</dict>
</plist>
PLIST

echo "APPL????" > "$APP/Contents/PkgInfo"
codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || echo "codesign (ad-hoc) skipped" >&2
echo "Bundled: $APP"

if [ "${1:-}" = "--dmg" ]; then
  DMG="$ROOT/dist/HugoKit-RS-${VERSION}.dmg"
  rm -f "$DMG"
  hdiutil create -volname "HugoKit RS ${VERSION}" -srcfolder "$APP" -ov -format UDZO "$DMG" >/dev/null
  echo "Disk image: $DMG"
fi
