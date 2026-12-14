#!/bin/sh
# SPDX-License-Identifier: MIT
# Builds the Debian package (arm64, statically linked).  packaging/build-deb.sh [--revision rev1]
# Needs the aarch64 Rust target and aarch64-linux-gnu-gcc (see .cargo/config.toml).
# Output: dist/ZeroAIComposer_<version>_<revision>_arm64.deb
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
CARGO=${CARGO:-cargo}
REVISION=rev1
while [ $# -gt 0 ]; do
    case "$1" in
        --revision) shift; REVISION=$1 ;;
        *) echo "unknown option: $1" >&2; exit 2 ;;
    esac
    shift
done
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -1)
[ -n "$VERSION" ] || { echo "cannot read the version from Cargo.toml" >&2; exit 1; }
APP=zeroaicomposer
NAME=ZeroAIComposer_${VERSION}_${REVISION}_arm64
STAGE="$ROOT/dist/deb/$NAME"
OUT="$ROOT/dist/$NAME.deb"

(cd "$ROOT" && "$CARGO" build --release --locked --target aarch64-unknown-linux-gnu -p zeroaicomposer-app)
BIN="$ROOT/target/aarch64-unknown-linux-gnu/release/$APP"
[ -x "$BIN" ] || { echo "missing $BIN" >&2; exit 1; }

DOC="$STAGE/usr/share/doc/$APP"
rm -rf "$STAGE"
install -d -m 755 "$STAGE/DEBIAN" "$STAGE/usr/bin" "$STAGE/usr/share/APPLaunch/applications" \
    "$STAGE/usr/share/APPLaunch/share/images" "$DOC"
install -m 755 "$BIN" "$STAGE/usr/bin/$APP"
install -m 644 "$ROOT/assets/images/$APP.png" "$STAGE/usr/share/APPLaunch/share/images/$APP.png"
cat > "$STAGE/usr/share/APPLaunch/applications/$APP.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=ZeroAIComposer
Comment=A tiny neural network writes new melodies
Exec=/usr/bin/$APP
Icon=share/images/$APP.png
Terminal=false
Categories=AudioVideo;Audio;Music;
StartupNotify=false
DESKTOP
chmod 644 "$STAGE/usr/share/APPLaunch/applications/$APP.desktop"
install -m 644 "$ROOT/README.md" "$ROOT/THIRD_PARTY.md" "$DOC/"
install -m 644 "$ROOT/LICENSE" "$DOC/copyright"

SIZE=$(du -sk --exclude=DEBIAN "$STAGE" | cut -f1)
cat > "$STAGE/DEBIAN/control" <<CONTROL
Package: $APP
Version: ${VERSION}-${REVISION}
Architecture: arm64
Maintainer: sukoshi1507 <17269210+sukoshi1507@users.noreply.github.com>
Installed-Size: ${SIZE}
Section: sound
Priority: optional
Depends: fonts-noto-cjk
Recommends: pipewire-bin | alsa-utils
Description: A tiny neural network that writes new melodies
 Pick one of sixteen styles, mix in a second one, and a small network invents a
 melody on the device, note by note; a band can accompany it, and it can
 sound like four old consoles. Kept as MIDI and WAV files, exported to
 NES and Game Boy ROMs or Sega VGM. Statically linked Rust build, no
 network access.
CONTROL
mkdir -p "$ROOT/dist"
dpkg-deb --root-owner-group --build "$STAGE" "$OUT"
echo "== done: $OUT"
