#!/bin/sh
# Builds the mobile example as an iOS app for the simulator, `dist/WeftMobile.app`, from a release
# build:
#
#   scripts/bundle-ios-sim.sh
#   xcrun simctl boot "iPhone 15" ; xcrun simctl install booted dist/WeftMobile.app
#   xcrun simctl launch --console booted dev.weft.mobile
#
# `WEFT_IOS_TARGET` (default `aarch64-apple-ios-sim`) is the target; `aarch64-apple-ios` makes an
# app for a device, which has to be signed with a profile before a phone runs it (not done here).
# WEFT_DIST (default `dist`) is the folder it makes things in.
set -eu

if [ "$(uname -s)" != Darwin ]; then
  echo "error: an iOS app is made on a Mac" >&2
  exit 1
fi
target="${WEFT_IOS_TARGET:-aarch64-apple-ios-sim}"
dist="${WEFT_DIST:-dist}"
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

cargo build -p weft-mobile --bin weft-mobile --release --locked --target "$target"
bin="${CARGO_TARGET_DIR:-target}/$target/release/weft-mobile"

app="$dist/WeftMobile.app"
rm -rf "$app"
mkdir -p "$app"
cp "$bin" "$app/weft-mobile"
version="$(awk -F'"' '/^version/ { print $2; exit }' Cargo.toml)"
cat > "$app/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>weft-mobile</string>
  <key>CFBundleIdentifier</key><string>dev.weft.mobile</string>
  <key>CFBundleName</key><string>Weft Mobile</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${version:-0.1.0}</string>
  <key>CFBundleVersion</key><string>1</string>
  <key>MinimumOSVersion</key><string>13.0</string>
  <key>UIDeviceFamily</key><array><integer>1</integer><integer>2</integer></array>
  <key>UIRequiredDeviceCapabilities</key><array><string>arm64</string><string>metal</string></array>
  <key>UILaunchScreen</key><dict/>
  <key>UISupportedInterfaceOrientations</key>
  <array>
    <string>UIInterfaceOrientationPortrait</string>
    <string>UIInterfaceOrientationLandscapeLeft</string>
    <string>UIInterfaceOrientationLandscapeRight</string>
  </array>
</dict>
</plist>
PLIST
codesign --force --sign - "$app" 2>/dev/null || true
echo "$app"
