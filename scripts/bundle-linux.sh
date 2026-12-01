#!/bin/sh
# Builds the gallery for a Linux desktop from a release build (which reads none of the WEFT_*
# variables of development), into `dist/`:
#
#   weft-gallery-<version>-linux-<arch>.tar.gz   a folder with the program, its desktop entry
#                                                and its icon; `./install.sh` puts them under
#                                                ~/.local, so a launcher finds it
#   Weft_Gallery-<version>-<arch>.AppImage       one file that runs anywhere, when
#                                                `appimagetool` is on the PATH
#
#   scripts/bundle-linux.sh
#
# The window library, the GPU library and the fonts are the system's (Vulkan or GL, X11 or
# Wayland): nothing of them is carried, so an AppImage made on an old system runs on more
# systems than one made on a new one. WEFT_DIST (default `dist`) is the folder it makes things in.
set -eu

. "$(dirname "$0")/bundle-common.sh"

if [ "$(uname -s)" != Linux ]; then
  echo "error: a Linux bundle is made on Linux" >&2
  exit 1
fi
arch="$(uname -m)"

cargo build -p weft-gallery --release --locked
exe="$target/release/weft-gallery"
check_release_ignores_dev_env "$exe"

desktop() {
  # The name of the entry is the application id the program gives the system, so a Wayland
  # compositor can tie its windows to it.
  cat <<ENTRY
[Desktop Entry]
Type=Application
Version=1.0
Name=Weft Gallery
Comment=What weft can draw today
Exec=$1
Icon=$2
Terminal=false
Categories=Development;
StartupWMClass=$app_id
ENTRY
}

# The tarball.
name="weft-gallery-$version-linux-$arch"
stage="$dist/$name"
rm -rf "$stage"
mkdir -p "$stage"
cp "$exe" "$stage/weft-gallery"
cp gallery/assets/icon/weft-256.png "$stage/weft-gallery.png"
desktop weft-gallery weft-gallery > "$stage/$app_id.desktop"
cat > "$stage/install.sh" <<'INSTALL'
#!/bin/sh
# Puts the program, its icon and its desktop entry under ~/.local (or $PREFIX).
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
prefix="${PREFIX:-$HOME/.local}"
mkdir -p "$prefix/bin" "$prefix/share/applications" "$prefix/share/icons/hicolor/256x256/apps"
install -m 755 "$here/weft-gallery" "$prefix/bin/weft-gallery"
install -m 644 "$here/weft-gallery.png" "$prefix/share/icons/hicolor/256x256/apps/weft-gallery.png"
sed "s|^Exec=.*|Exec=$prefix/bin/weft-gallery|" "$here/dev.weft.gallery.desktop" > "$prefix/share/applications/dev.weft.gallery.desktop"
echo "installed under $prefix"
INSTALL
chmod 755 "$stage/install.sh" "$stage/weft-gallery"
if command -v desktop-file-validate >/dev/null 2>&1; then
  desktop-file-validate "$stage/$app_id.desktop"
fi
COPYFILE_DISABLE=1 tar -C "$dist" -czf "$dist/$name.tar.gz" "$name"
echo "built $dist/$name.tar.gz"

# The AppImage.
if command -v appimagetool >/dev/null 2>&1; then
  appdir="$dist/Weft_Gallery.AppDir"
  rm -rf "$appdir"
  mkdir -p "$appdir/usr/bin"
  cp "$exe" "$appdir/usr/bin/weft-gallery"
  cp gallery/assets/icon/weft-256.png "$appdir/weft-gallery.png"
  cp gallery/assets/icon/weft-256.png "$appdir/.DirIcon"
  desktop weft-gallery weft-gallery > "$appdir/$app_id.desktop"
  cat > "$appdir/AppRun" <<'RUN'
#!/bin/sh
exec "$(dirname "$(readlink -f "$0")")/usr/bin/weft-gallery" "$@"
RUN
  chmod 755 "$appdir/AppRun"
  image="$dist/Weft_Gallery-$version-$arch.AppImage"
  ARCH="$arch" appimagetool "$appdir" "$image"
  rm -rf "$appdir"
  echo "built $image"
else
  echo "appimagetool is not on the PATH: no AppImage (https://github.com/AppImage/appimagetool); the tarball is made"
fi
