#!/usr/bin/env bash
# Regenerate patches/makepad/android-activity-bridge.patch.
#
# The patch is what Wadhu changes in cargo-makepad's MakepadActivity.java and
# compile.rs beyond the snippet / copy steps of apply-android-activity-bridge.sh:
# the difference between those steps run on the pristine file at MAKEPAD_REV
# (taken from cargo's git db) and TARGET, a tree that has the edits. Bash +
# git + diff only.
#
#   TARGET=/path/to/tree-with-the-edits ./scripts/make-android-bridge-patch.sh
# (TARGET defaults to MAKEPAD_ROOT: edit there, regenerate, commit the patch.)
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=android-env.sh
source "$ROOT/scripts/android-env.sh"
resolve_makepad_root 2>/dev/null || true
TARGET="${TARGET:-${MAKEPAD_ROOT:-$ROOT/vendor/makepad-full}}"
CARGO_DB="${CARGO_HOME:-$HOME/.cargo}/git/db/makepad-ec2f134f34cd9f98"
FILES=(
  tools/cargo_makepad/src/android/compile.rs
  tools/cargo_makepad/src/android/java/dev/makepad/android/MakepadActivity.java
)
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
for f in "${FILES[@]}"; do
  mkdir -p "$TMP/$(dirname "$f")"
  git -C "$CARGO_DB" show "$MAKEPAD_REV:$f" > "$TMP/$f"
done
mkdir -p "$TMP/tools/cargo_makepad/src/android/res/values"
WADHU_BRIDGE_NO_PATCH=1 MAKEPAD_ROOT="$TMP" bash "$ROOT/scripts/apply-android-activity-bridge.sh" >/dev/null
OUT="$ROOT/patches/makepad/android-activity-bridge.patch"
: > "$OUT"
for f in "${FILES[@]}"; do
  diff -u --label "a/$f" --label "b/$f" "$TMP/$f" "$TARGET/$f" >> "$OUT" || true
done
echo "wrote $OUT ($(wc -l < "$OUT") lines)"
