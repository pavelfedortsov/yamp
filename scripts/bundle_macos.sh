#!/usr/bin/env bash
# Build a self-contained YAMP.app and optionally install it into /Applications.
#
#   scripts/bundle_macos.sh                 # package target/debug/yamp -> dist/YAMP.app
#   scripts/bundle_macos.sh --release       # build and package the release binary
#   scripts/bundle_macos.sh --install       # additionally replace /Applications/YAMP.app
#   scripts/bundle_macos.sh --release --install
#
# The .app bundles the binary, Info.plist and AppIcon.icns; fonts and artwork are embedded
# in the executable, so nothing else is needed at runtime.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

PROFILE="debug"
INSTALL=0
for arg in "$@"; do
    case "$arg" in
        --release) PROFILE="release" ;;
        --debug) PROFILE="debug" ;;
        --install) INSTALL=1 ;;
        -h|--help)
            sed -n '2,12p' "$0" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        *)
            echo "unknown argument: $arg" >&2
            exit 2
            ;;
    esac
done

echo "==> cargo build ($PROFILE)"
if [ "$PROFILE" = "release" ]; then
    # Keep local paths out of diagnostics embedded in public binaries.
    export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/build --remap-path-prefix=/private/var/folders=/tmp"
    export CFLAGS="${CFLAGS:-} -ffile-prefix-map=$HOME=/build"
    cargo build --release --locked --quiet
    BIN="$ROOT/target/release/yamp"
else
    cargo build
    BIN="$ROOT/target/debug/yamp"
fi

APP="$ROOT/dist/YAMP.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

cp "$BIN" "$APP/Contents/MacOS/yamp"
# Drop DWARF/local symbols: the dev binary shrinks from ~81 MB to ~55 MB and starts the same.
strip "$APP/Contents/MacOS/yamp" 2>/dev/null || true
chmod 755 "$APP/Contents/MacOS/yamp"
cp "$ROOT/packaging/macos/Info.plist" "$APP/Contents/Info.plist"
cp "$ROOT/assets/AppIcon.icns" "$APP/Contents/Resources/AppIcon.icns"
printf 'APPL????' > "$APP/Contents/PkgInfo"

echo "==> ad-hoc codesign"
codesign --force --deep --sign - "$APP" >/dev/null

echo "==> packaged $APP"
du -sh "$APP"

if [ "$INSTALL" = "1" ]; then
    DEST="/Applications/YAMP.app"
    echo "==> installing to $DEST"
    rm -rf "$DEST"
    cp -R "$APP" "$DEST"
    codesign --force --deep --sign - "$DEST" >/dev/null
    # Ask LaunchServices to pick up the icon and metadata immediately.
    /System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$DEST" >/dev/null 2>&1 || true
    echo "==> installed $DEST"
fi
