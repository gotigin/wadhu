#!/usr/bin/env bash
# Insert Wadhu's activity methods into cargo-makepad's activity: shareText /
# readContentUri (MakepadActivity-share.java), keepScreenOn
# (MakepadActivity-keep-awake.java) and writeContentUri
# (MakepadActivity-write.java). Each snippet goes in only when its method
# is missing, so a checkout bridged before a snippet existed still gets it.
# The Java that ships in the APK lives in MAKEPAD_ROOT, not in vendor/makepad
# (setup-makepad.sh does not copy tools/). Idempotent. Bash only 
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=android-env.sh
source "$ROOT/scripts/android-env.sh"
resolve_makepad_root
JAVA="$MAKEPAD_ROOT/tools/cargo_makepad/src/android/java/dev/makepad/android/MakepadActivity.java"
if [[ ! -f "$JAVA" ]]; then
  echo "MakepadActivity.java not found under $MAKEPAD_ROOT" >&2
  exit 1
fi

NEEDLE='    public void copyToClipboard(String content) {'
if ! grep -qF "$NEEDLE" "$JAVA"; then
  echo "copyToClipboard anchor missing in MakepadActivity.java" >&2
  exit 1
fi

# Add an import once (after the Activity import).
ensure_import() {
  local line="$1"
  if ! grep -qF "$line" "$JAVA"; then
    sed -i "s|import android.app.Activity;|import android.app.Activity;\n${line}|" "$JAVA"
  fi
}

# Insert snippet file $1 immediately before copyToClipboard.
insert_snippet() {
  local snippet="$1" tmp
  tmp="$(mktemp)"
  {
    # Everything before the needle
    awk -v needle="$NEEDLE" '
      index($0, needle) == 1 { exit }
      { print }
    ' "$JAVA"
    cat "$snippet"
    # Needle and the rest
    awk -v needle="$NEEDLE" '
      found || index($0, needle) == 1 { found = 1; print }
    ' "$JAVA"
  } > "$tmp"
  mv -f "$tmp" "$JAVA"
}

if grep -q 'public void shareText' "$JAVA" && grep -q 'public byte\[\] readContentUri' "$JAVA"; then
  echo "Android share/content bridge already present."
else
  ensure_import 'import android.content.Intent;'
  ensure_import 'import android.net.Uri;'
  ensure_import 'import java.io.ByteArrayOutputStream;'
  ensure_import 'import java.io.InputStream;'
  insert_snippet "$ROOT/patches/makepad/MakepadActivity-share.java"
  echo "Inserted shareText and readContentUri into $JAVA"
fi

if grep -q 'public void keepScreenOn' "$JAVA"; then
  echo "Android keep-awake bridge already present."
else
  insert_snippet "$ROOT/patches/makepad/MakepadActivity-keep-awake.java"
  echo "Inserted keepScreenOn into $JAVA"
fi

if grep -q 'public boolean writeContentUri' "$JAVA"; then
  echo "Android write-to-picked-file bridge already present."
else
  insert_snippet "$ROOT/patches/makepad/MakepadActivity-write.java"
  echo "Inserted writeContentUri into $JAVA"
fi

PRINT_MARK='    // Wadhu: PrintManager + Bluetooth SPP + USB host ESC/POS.'
if grep -q 'wadhuEscposPieceEnds' "$JAVA"; then
  echo "Android print/Bluetooth/USB bridge already present."
elif grep -q 'public boolean printDocument' "$JAVA"; then
  # Upstream (or prior) printDocument is enough for apps that do not need
  # Wadhu ESC/POS Bluetooth/USB helpers — leave it, no warning.
  echo "Android print bridge already present."
else
  if grep -qF "$PRINT_MARK" "$JAVA"; then
    # An older snippet wrote each ticket in one burst (the head kept the
    # first few lines). It was inserted last, right before the needle: drop
    # it, then insert the current one below.
    tmp="$(mktemp)"
    awk -v mark="$PRINT_MARK" -v needle="$NEEDLE" '
      $0 == mark { skip = 1 }
      skip && index($0, needle) == 1 { skip = 0 }
      !skip { print }
    ' "$JAVA" > "$tmp"
    mv -f "$tmp" "$JAVA"
    echo "Removed the older print/Bluetooth/USB bridge from $JAVA"
  fi
  ensure_import 'import android.bluetooth.BluetoothAdapter;'
  ensure_import 'import android.bluetooth.BluetoothDevice;'
  ensure_import 'import android.bluetooth.BluetoothManager;'
  ensure_import 'import android.bluetooth.BluetoothSocket;'
  ensure_import 'import android.hardware.usb.UsbConstants;'
  ensure_import 'import android.hardware.usb.UsbDevice;'
  ensure_import 'import android.hardware.usb.UsbDeviceConnection;'
  ensure_import 'import android.hardware.usb.UsbEndpoint;'
  ensure_import 'import android.hardware.usb.UsbInterface;'
  ensure_import 'import android.hardware.usb.UsbManager;'
  ensure_import 'import android.print.PrintAttributes;'
  ensure_import 'import android.print.PrintDocumentAdapter;'
  ensure_import 'import android.print.PrintDocumentInfo;'
  ensure_import 'import android.print.PrintManager;'
  ensure_import 'import java.util.UUID;'
  insert_snippet "$ROOT/patches/makepad/MakepadActivity-print.java"
  echo "Inserted printDocument / Bluetooth / USB into $JAVA"
fi

SMS_MARK='    // Wadhu SMS Gateway: SmsManager send for local SIM radio.'
if grep -q 'wadhuSmsPieceEnds' "$JAVA" && ! grep -q 'keepGatewayAlive(' "$JAVA"; then
  # An older SMS piece (no foreground keep-alive service): take it out so the
  # current one goes in below.
  sed -i "\|^$SMS_MARK\$|,\|^    // wadhuSmsPieceEnds\$|d" "$JAVA"
  echo "Removed the older SMS bridge (no keepGatewayAlive) from $JAVA"
fi
if grep -q 'wadhuSmsPieceEnds' "$JAVA"; then
  echo "Android SMS bridge already present."
elif grep -qF "$SMS_MARK" "$JAVA"; then
  echo "Android SMS bridge marker present without end marker — check $JAVA" >&2
else
  insert_snippet "$ROOT/patches/makepad/MakepadActivity-sms.java"
  echo "Inserted sendSms / smsRadioStatus into $JAVA"
fi

SMS_BT_MARK='    // Wadhu SMS Gateway: Classic RFCOMM SPP server for offline SMS jobs.'
if grep -q 'wadhuSmsBtPieceEnds' "$JAVA"; then
  echo "Android SMS Bluetooth RFCOMM bridge already present."
elif grep -qF "$SMS_BT_MARK" "$JAVA"; then
  echo "Android SMS BT bridge marker present without end marker — check $JAVA" >&2
else
  ensure_import 'import android.bluetooth.BluetoothAdapter;'
  ensure_import 'import android.bluetooth.BluetoothDevice;'
  ensure_import 'import android.bluetooth.BluetoothServerSocket;'
  ensure_import 'import android.bluetooth.BluetoothSocket;'
  insert_snippet "$ROOT/patches/makepad/MakepadActivity-sms-bt.java"
  echo "Inserted btRfcomm* RFCOMM SPP server into $JAVA"
fi

JAVA_DIR="$(dirname "$JAVA")"
HELPER_DST="$JAVA_DIR/ImeInsetsAnimationHelper.java"
HELPER_SRC="$ROOT/patches/makepad/ImeInsetsAnimationHelper.java"
if [[ -f "$HELPER_SRC" ]]; then
  if [[ ! -f "$HELPER_DST" ]] || ! cmp -s "$HELPER_SRC" "$HELPER_DST"; then
    cp -f "$HELPER_SRC" "$HELPER_DST"
    echo "Installed ImeInsetsAnimationHelper.java into $JAVA_DIR"
  else
    echo "ImeInsetsAnimationHelper.java already current."
  fi
fi

COMPILE_RS="$MAKEPAD_ROOT/tools/cargo_makepad/src/android/compile.rs"

# --- Gotigin bridge of Makepad PR #1432 ("Compiling shaders" cover) ---
# DROP this whole block when MAKEPAD_REV / makepad-full already ships #1432
# (showShaderCompileScreen + PIPELINE_CACHE_COLD). See Kumkaj docs/DEV.md § Android
# first-launch shader compile.
SHADER_SCREEN_JAVA="$ROOT/patches/makepad/MakepadShaderCompileScreen.java"
SHADER_SCREEN_DST="$MAKEPAD_ROOT/tools/cargo_makepad/src/android/java/dev/makepad/android/MakepadShaderCompileScreen.java"
if [[ -f "$SHADER_SCREEN_JAVA" ]]; then
  cp "$SHADER_SCREEN_JAVA" "$SHADER_SCREEN_DST"
fi
RES_VALUES="$MAKEPAD_ROOT/tools/cargo_makepad/src/android/res/values"
mkdir -p "$RES_VALUES"
for xml in makepad_shader_compile_colors.xml makepad_shader_compile_strings.xml; do
  if [[ -f "$ROOT/patches/makepad/$xml" ]]; then
    cp "$ROOT/patches/makepad/$xml" "$RES_VALUES/$xml"
  fi
done
COMPILE_RS="$MAKEPAD_ROOT/tools/cargo_makepad/src/android/compile.rs"
if [[ -f "$COMPILE_RS" ]] && ! grep -qF 'MakepadShaderCompileScreen.java' "$COMPILE_RS"; then
  sed -i 's|makepad_java_classes_dir.join("MakepadActivity.java"),|makepad_java_classes_dir.join("MakepadActivity.java"),\n        // First-launch "Compiling shaders" cover (Gotigin bridge of Makepad PR #1432).\n        makepad_java_classes_dir.join("MakepadShaderCompileScreen.java"),|' "$COMPILE_RS"
  echo "Registered MakepadShaderCompileScreen.java in compile.rs"
fi

# --- The rest of Wadhu's edits to cargo-makepad: one patch -----------------
# MakepadActivity.java and cargo-makepad's compile.rs also carry edits that are
# not snippets: the IME re-tap and API-26 guards, the clipboard-bar fixes, the
# runtime drawable lookup, the IME inset height work and its probe wiring, the
# Android asset pruning and menu-asset packaging, the "Compiling shaders"
# cover (Makepad PR #1432) and the registrations of the classes above in
# compile.rs. They live in patches/makepad/android-activity-bridge.patch — a
# plain unified diff against what the steps above leave (regenerate it with
# scripts/make-android-bridge-patch.sh after changing either side).
# Idempotent: already applied → nothing to do.
if [[ "${WADHU_BRIDGE_NO_PATCH:-}" == "1" ]]; then
  # scripts/make-android-bridge-patch.sh: stop after the steps above.
  exit 0
fi
BRIDGE_PATCH="$ROOT/patches/makepad/android-activity-bridge.patch"
CM_TOOL="$MAKEPAD_ROOT/tools/cargo_makepad"
if [[ ! -f "$BRIDGE_PATCH" ]]; then
  echo "error: $BRIDGE_PATCH missing" >&2
  exit 1
fi
if patch -p1 -d "$MAKEPAD_ROOT" -R --dry-run -s -f < "$BRIDGE_PATCH" >/dev/null 2>&1; then
  echo "Android activity bridge patch already applied."
elif patch -p1 -d "$MAKEPAD_ROOT" --dry-run -s -f < "$BRIDGE_PATCH" >/dev/null 2>&1; then
  patch -p1 -d "$MAKEPAD_ROOT" -s -f < "$BRIDGE_PATCH"
  echo "Applied patches/makepad/android-activity-bridge.patch to $CM_TOOL"
else
  echo "error: android-activity-bridge.patch neither applies nor is already applied in $MAKEPAD_ROOT." >&2
  echo "  The tree was edited by hand or by an older version of this script. Re-create it and run again:" >&2
  echo "  rm -rf \"\$MAKEPAD_ROOT\"   # vendor/makepad-full is re-created at the pinned MAKEPAD_REV by android-env.sh (ensure_makepad_full)" >&2
  exit 1
fi
