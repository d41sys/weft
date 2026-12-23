#!/bin/sh
# Builds the gallery as a macOS app, `dist/Weft Gallery.app`, and a zip of it, from a release
# build (which reads none of the WEFT_* variables of development):
#
#   scripts/bundle-macos.sh
#
# It signs ad hoc by default, which is enough for the app to run on the Mac that built it and
# for notifications and the other things that want a bundle. A copy that is downloaded is held
# by Gatekeeper until it is signed with a Developer ID and notarised; that is done with these
# variables, and each step runs only when its variable is set:
#
#   WEFT_SIGN_IDENTITY   a Developer ID Application identity, as `security find-identity -v -p
#                        codesigning` lists it ("Developer ID Application: Name (TEAMID)").
#                        The app is signed with the hardened runtime and a secure timestamp.
#   WEFT_ENTITLEMENTS    a property list of entitlements to sign with (none are needed by
#                        what the gallery does today).
#   WEFT_NOTARY_PROFILE  a keychain profile made once with
#                        `xcrun notarytool store-credentials <profile> --apple-id <id>
#                        --team-id <TEAMID>`. The zip is sent with `notarytool submit --wait`,
#                        and the ticket is stapled to the app so it opens offline. It needs
#                        WEFT_SIGN_IDENTITY.
#
#   WEFT_SIGN_IDENTITY="Developer ID Application: Name (TEAMID)" \
#   WEFT_NOTARY_PROFILE=weft-notary scripts/bundle-macos.sh
#
# WEFT_DIST (default `dist`) is the folder it makes things in.
set -eu

. "$(dirname "$0")/bundle-common.sh"

if [ "$(uname -s)" != Darwin ]; then
  echo "error: an app bundle for macOS is made on a Mac" >&2
  exit 1
fi
identity="${WEFT_SIGN_IDENTITY:--}"
if [ -n "${WEFT_NOTARY_PROFILE:-}" ] && [ "$identity" = - ]; then
  echo "error: WEFT_NOTARY_PROFILE needs WEFT_SIGN_IDENTITY: an ad hoc signature is not notarised" >&2
  exit 2
fi

cargo build -p weft-gallery --release --locked
exe="$target/release/weft-gallery"
check_release_ignores_dev_env "$exe"

app="$dist/Weft Gallery.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$exe" "$app/Contents/MacOS/weft-gallery"
cp gallery/assets/icon/weft.icns "$app/Contents/Resources/weft.icns"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleExecutable</key><string>weft-gallery</string>
  <key>CFBundleIconFile</key><string>weft</string>
  <key>CFBundleIdentifier</key><string>$app_id</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleName</key><string>Weft Gallery</string>
  <key>CFBundleDisplayName</key><string>Weft Gallery</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>CFBundleURLTypes</key>
  <array>
    <dict>
      <key>CFBundleURLName</key><string>$app_id</string>
      <key>CFBundleURLSchemes</key><array><string>weft-gallery</string></array>
    </dict>
  </array>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSMicrophoneUsageDescription</key><string>The gallery records from the microphone on its Captions and microphone page.</string>
  <key>NSPrincipalClass</key><string>NSApplication</string>
</dict>
</plist>
PLIST
plutil -lint "$app/Contents/Info.plist" >/dev/null

if [ "$identity" = - ]; then
  codesign --force --sign - "$app"
  echo "signed ad hoc: it runs here; to hand it to others see the notes at the top of this script"
else
  set -- --force --timestamp --options runtime --sign "$identity"
  [ -n "${WEFT_ENTITLEMENTS:-}" ] && set -- "$@" --entitlements "$WEFT_ENTITLEMENTS"
  codesign "$@" "$app"
  echo "signed with: $identity"
fi
codesign --verify --strict --verbose=1 "$app"

zip="$dist/weft-gallery-$version-macos.zip"
rm -f "$zip"
ditto -c -k --keepParent "$app" "$zip"

if [ -n "${WEFT_NOTARY_PROFILE:-}" ]; then
  xcrun notarytool submit "$zip" --keychain-profile "$WEFT_NOTARY_PROFILE" --wait
  xcrun stapler staple "$app"
  # The zip that is handed out holds the stapled app.
  rm -f "$zip"
  ditto -c -k --keepParent "$app" "$zip"
  spctl --assess --type execute --verbose "$app"
  echo "notarised and stapled"
fi

echo "built $app"
echo "built $zip"
