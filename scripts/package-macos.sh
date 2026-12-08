#!/bin/zsh
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

VERSION="$(awk -F'"' '/^version = / { print $2; exit }' src-tauri/Cargo.toml)"
APP_NAME="Islet"
APP="$ROOT/build/$APP_NAME.app"
# Fewer parallel jobs keep a laptop cooler; override with JOBS=8.
JOBS="${JOBS:-4}"

# Release settings from .env (see .env.example); the environment wins.
if [ -f "$ROOT/.env" ]; then
  while IFS='=' read -r key value; do
    case "$key" in ''|\#*) continue ;; esac
    if [ -n "$value" ] && [ -z "${(P)key:-}" ]; then export "$key=$value"; fi
  done < "$ROOT/.env"
fi
# Both are compiled in: the Microsoft sign-in client ID and the update source.
if [ -n "${MC_LAUNCHER_CLIENT_ID:-}" ]; then
  echo "==> Microsoft sign-in: built in"
else
  echo "==> warning: MC_LAUNCHER_CLIENT_ID is not set; Microsoft sign-in will ask for a client ID"
fi
if [ -n "${MC_LAUNCHER_UPDATE_URL:-}" ]; then
  case "$MC_LAUNCHER_UPDATE_URL" in
    https://*) echo "==> update source: $MC_LAUNCHER_UPDATE_URL" ;;
    *) echo "MC_LAUNCHER_UPDATE_URL must be an https address" >&2; exit 1 ;;
  esac
else
  echo "==> warning: MC_LAUNCHER_UPDATE_URL is not set; this build won't check for updates"
fi
export MC_LAUNCHER_CLIENT_ID="${MC_LAUNCHER_CLIENT_ID:-}" \
       MC_LAUNCHER_CURSEFORGE_URL="${MC_LAUNCHER_CURSEFORGE_URL:-}" \
       MC_LAUNCHER_UPDATE_URL="${MC_LAUNCHER_UPDATE_URL:-}" \
       MC_LAUNCHER_UPDATE_PUBKEY="${MC_LAUNCHER_UPDATE_PUBKEY:-}"

# Keep this machine's paths (user name, cargo registry, checkout) out of the
# binary's panic messages. RUSTFLAGS splits on spaces, so a path with one is
# left as it is; each flag is added once, as a changed RUSTFLAGS rebuilds
# every dependency.
for map in "${CARGO_HOME:-$HOME/.cargo}=/cargo" "$ROOT=/islet"; do
  flag="--remap-path-prefix=$map"
  case "$map" in *" "*) continue ;; esac
  case " ${RUSTFLAGS:-} " in *" $flag "*) ;; *) RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }$flag" ;; esac
done
export RUSTFLAGS

# Keep Tauri's bundler from seeing an empty APPLE_SIGNING_IDENTITY (for example
# an unset GitHub Actions secret) or signing before `strip -x` invalidates it;
# this script signs and notarizes the stripped .app below.
SIGN_IDENTITY="${APPLE_SIGNING_IDENTITY:-}"
NOTARIZE_APPLE_ID="${APPLE_ID:-}"
NOTARIZE_APPLE_TEAM_ID="${APPLE_TEAM_ID:-}"
NOTARIZE_APPLE_PASSWORD="${APPLE_PASSWORD:-}"
unset APPLE_SIGNING_IDENTITY APPLE_ID APPLE_TEAM_ID APPLE_PASSWORD

echo "==> building web UI and release app (jobs: $JOBS)"
[ -d node_modules ] || npm install
if [ "${SKIP_TESTS:-0}" != "1" ]; then
  CARGO_BUILD_JOBS="$JOBS" cargo test --locked -p islet --all-targets
  npm test
fi
CARGO_BUILD_JOBS="$JOBS" npm run tauri build -- --bundles app

echo "==> copying to $APP"
rm -rf "$APP"
mkdir -p "$ROOT/build"
cp -R "$ROOT/target/release/bundle/macos/$APP_NAME.app" "$APP"

# Strip only the final executable. Stripping proc-macro dylibs during the Cargo
# build breaks Rust 1.96, so Cargo's release profile keeps symbols.
strip -x "$APP/Contents/MacOS/islet" 2>/dev/null || true

# With a Developer ID certificate in the keychain, sign for real and send
# the app to Apple for notarization, so it opens on other Macs without the
# "unidentified developer" block. Set:
#   APPLE_SIGNING_IDENTITY  "Developer ID Application: Name (TEAMID)"
#   APPLE_ID, APPLE_TEAM_ID, APPLE_PASSWORD (an app-specific password)
# Without them the app is signed ad hoc, which is enough on this Mac only.
if [ -n "$SIGN_IDENTITY" ]; then
  echo "==> signing with $SIGN_IDENTITY"
  codesign --force --deep --options runtime --timestamp --sign "$SIGN_IDENTITY" "$APP"
  codesign --verify --strict --deep "$APP"
  if [ -n "$NOTARIZE_APPLE_ID" ] && [ -n "$NOTARIZE_APPLE_TEAM_ID" ] && [ -n "$NOTARIZE_APPLE_PASSWORD" ]; then
    echo "==> notarizing (a few minutes)"
    ZIP="$ROOT/build/$APP_NAME-notarize.zip"
    rm -f "$ZIP"
    ditto -c -k --keepParent "$APP" "$ZIP"
    xcrun notarytool submit "$ZIP" --apple-id "$NOTARIZE_APPLE_ID" --team-id "$NOTARIZE_APPLE_TEAM_ID" --password "$NOTARIZE_APPLE_PASSWORD" --wait
    xcrun stapler staple "$APP"
    rm -f "$ZIP"
    spctl --assess --type execute --verbose "$APP"
  else
    echo "==> skipping notarization: set APPLE_ID, APPLE_TEAM_ID and APPLE_PASSWORD"
  fi
else
  echo "==> ad-hoc signing (set APPLE_SIGNING_IDENTITY to sign for distribution)"
  codesign --force --sign - --timestamp=none "$APP"
  codesign --verify --strict "$APP"
fi

# A disk image for sharing: includes an Applications symlink, volume icon,
# and Finder drag-to-install layout so players install into /Applications
# instead of launching directly from the read-only DMG (which triggers
# App Translocation and prevents in-app self-updates).
if [ "${DMG:-1}" = "1" ]; then
  DMG_PATH="$ROOT/build/Islet-$VERSION-$(uname -m).dmg"
  DMG_STAGE="$(mktemp -d "${TMPDIR:-/tmp}/islet-dmg-stage.XXXXXX")"
  DMG_RW="$ROOT/build/.Islet-$VERSION-rw.dmg"
  DMG_MOUNT=""
  DMG_TMP_MOUNT=""
  cleanup_dmg() {
    if [ -n "${DMG_MOUNT:-}" ] && [ -d "$DMG_MOUNT" ]; then
      hdiutil detach "$DMG_MOUNT" >/dev/null 2>&1 || hdiutil detach -force "$DMG_MOUNT" >/dev/null 2>&1 || true
    fi
    if [ -n "${DMG_TMP_MOUNT:-}" ] && [ -d "$DMG_TMP_MOUNT" ]; then
      rmdir "$DMG_TMP_MOUNT" >/dev/null 2>&1 || true
    fi
    rm -rf "$DMG_STAGE" "$DMG_RW"
  }
  trap cleanup_dmg EXIT

  rm -f "$DMG_PATH" "$DMG_RW"
  ditto "$APP" "$DMG_STAGE/$APP_NAME.app"
  ln -s /Applications "$DMG_STAGE/Applications"

  BG_SRC="$ROOT/src-tauri/icons/dmg-background.png"
  ICON_SRC="$ROOT/src-tauri/icons/icon.icns"
  if [ -f "$BG_SRC" ]; then
    mkdir -p "$DMG_STAGE/.background"
    cp "$BG_SRC" "$DMG_STAGE/.background/background.png"
  fi
  if [ -f "$ICON_SRC" ]; then
    cp "$ICON_SRC" "$DMG_STAGE/.VolumeIcon.icns"
  fi

  # Allocate enough space for the app bundle, Finder .DS_Store, and filesystem overhead.
  STAGE_KB="$(du -sk "$DMG_STAGE" | awk '{ print $1 }')"
  RW_MB=$(( (STAGE_KB / 1024) + 32 ))
  hdiutil create -volname "$APP_NAME" -srcfolder "$DMG_STAGE" -fs HFS+ -size "${RW_MB}m" -ov -format UDRW "$DMG_RW" >/dev/null

  DMG_MOUNT="/Volumes/$APP_NAME"
  # Avoid colliding with an already-mounted Islet DMG on a developer Mac.
  if [ -e "$DMG_MOUNT" ]; then
    DMG_TMP_MOUNT="$(mktemp -d "${TMPDIR:-/tmp}/islet-dmg-mount.XXXXXX")"
    DMG_MOUNT="$DMG_TMP_MOUNT"
    hdiutil attach -readwrite -noverify -noautoopen -mountpoint "$DMG_MOUNT" "$DMG_RW" >/dev/null
  else
    hdiutil attach -readwrite -noverify -noautoopen "$DMG_RW" >/dev/null
  fi

  if [ -d "$DMG_MOUNT/.background" ]; then
    chflags hidden "$DMG_MOUNT/.background" 2>/dev/null || true
    command -v SetFile >/dev/null 2>&1 && SetFile -a V "$DMG_MOUNT/.background" 2>/dev/null || true
  fi
  if [ -f "$DMG_MOUNT/.VolumeIcon.icns" ] && command -v SetFile >/dev/null 2>&1; then
    SetFile -a C "$DMG_MOUNT" 2>/dev/null || true
  fi

  # Write deterministic Finder window layout (.DS_Store) offline via Python
  # ds-store + mac-alias (no Finder GUI or macOS TCC permission required).
  if [ "${DMG_LAYOUT:-1}" = "1" ] && [ -f "$ROOT/scripts/dmg-layout.py" ]; then
    if ! python3 "$ROOT/scripts/dmg-layout.py" "$DMG_MOUNT" "$APP_NAME.app"; then
      echo "==> note: Finder DMG layout skipped; Applications symlink preserved"
    fi
  fi

  sync
  hdiutil detach "$DMG_MOUNT" >/dev/null 2>&1 || { sleep 1; hdiutil detach -force "$DMG_MOUNT" >/dev/null; }
  DMG_MOUNT=""
  hdiutil convert "$DMG_RW" -format UDZO -imagekey zlib-level=9 -ov -o "$DMG_PATH" >/dev/null
  cleanup_dmg
  trap - EXIT

  [ -n "$SIGN_IDENTITY" ] && codesign --force --sign "$SIGN_IDENTITY" --timestamp "$DMG_PATH"
  echo "dmg: $DMG_PATH"
  # The DMG's entry in the update manifest, once its upload address is known.
  if [ -n "${RELEASE_BASE_URL:-}" ] && [ -n "${RELEASE_PAGE:-}" ]; then
    ARCH="$(uname -m)"; [ "$ARCH" = "arm64" ] && ARCH="aarch64"
    SIGN_ARGS=()
    [ -n "${UPDATE_SIGNING_KEY:-}" ] && SIGN_ARGS=(--sign-key-env UPDATE_SIGNING_KEY)
    python3 "$ROOT/scripts/update-manifest.py" "$ROOT/build/latest.json" --version "$VERSION" \
      --page "$RELEASE_PAGE" --base-url "$RELEASE_BASE_URL" --notes "${RELEASE_NOTES:-}" "${SIGN_ARGS[@]}" "macos-$ARCH=$DMG_PATH"
    echo "upload $DMG_PATH to $RELEASE_BASE_URL, then build/latest.json (+ .sig) to $MC_LAUNCHER_UPDATE_URL"
  fi
fi

echo
echo "built: $APP"
echo "version: $VERSION"
du -sh "$APP"
