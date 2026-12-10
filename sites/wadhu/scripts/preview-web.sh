#!/usr/bin/env bash
# Stage the wadhu.com tree the way deploy does, then serve it locally.
# No Firebase upload.
#
#   ./sites/wadhu/scripts/preview-web.sh
#   ./sites/wadhu/scripts/preview-web.sh --no-build
#
# --no-build skips the wasm compile. If a release package is already in
# target/, it is staged; otherwise public/ still receives static/ and
# /i18n so pack URLs can be checked.
# Serves http://127.0.0.1:8020 and starts this site's Firebase Auth Emulator
# on :9120 (scripts/dev-stack.sh) for sign-in; stopping the preview (Ctrl+C)
# stops the emulator it started. DEV_STACK=0 serves the files alone. If :8020 is
# already in use, it stops with an error instead of taking the port.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
SITE="$ROOT/sites/wadhu"
OUT="$SITE/public"
WASM_PKG="$ROOT/target/makepad-wasm-app/release/wadhu-site"
PORT="${PORT:-8020}"
DO_BUILD=1

for arg in "$@"; do
  case "$arg" in
    --no-build) DO_BUILD=0 ;;
    -h|--help) sed -n '2,14p' "$0"; exit 0 ;;
    *) echo "Unknown arg: $arg" >&2; exit 1 ;;
  esac
done

# A port already in use (another preview or run-web of this site, or any other program) is
# refused, never taken — checked before any build.
if (exec 3<>"/dev/tcp/127.0.0.1/$PORT") 2>/dev/null; then
  echo "error: port $PORT is already in use (another preview of this site?) — stop that first" >&2
  exit 1
fi

if [[ "$DO_BUILD" -eq 1 ]]; then
  echo "1/3 Build Makepad wasm (wadhu-site, release)"
  (
    cd "$ROOT"
    # -Z trim-paths: panic locations and file!() say /rustc/<hash>/library/…,
    # /cargo/registry/<id>/<crate>-<version>/… or a workspace-relative path,
    # never $HOME/.rustup or $HOME/.cargo (cargo-makepad sets RUSTFLAGS itself;
    # arguments after `build` reach cargo as they are).
    cargo run -q --manifest-path vendor/makepad-full/tools/cargo_makepad/Cargo.toml -- \
      wasm --no-threads --strip build -p wadhu-site --release \
      -Z trim-paths --config 'profile.release.trim-paths="object"'
  )
fi

mkdir -p "$OUT"
if [[ -f "$WASM_PKG/index.html" && -f "$WASM_PKG/wadhu-site.wasm" ]]; then
  echo "Stage $OUT from $WASM_PKG"
  rsync -a --exclude='*.br' "$WASM_PKG/" "$OUT/"
  "$SITE/scripts/overlay-legal-onto-pkg.sh" "$OUT"
else
  echo "note: no release wasm at $WASM_PKG — staging static and /i18n only" >&2
  rsync -a "$SITE/static/" "$OUT/"
fi

# Language packs (site i18n): the wasm and site-i18n.js fetch /i18n/<code>.tsv.
mkdir -p "$OUT/i18n" "$OUT/js"
cp "$SITE"/translations/*.tsv "$OUT/i18n/"
cp "$SITE/static/js/lang-nav.js" "$OUT/js/lang-nav.js"
cp "$SITE/static/js/site-i18n.js" "$OUT/js/site-i18n.js"

echo "Serving $OUT at http://127.0.0.1:${PORT}/ (Ctrl+C to stop)"
echo "    /i18n/hi.tsv and /i18n/ur.tsv are the Hindi and Urdu packs"
# Dev = complete local: this site's Firebase Auth Emulator (scripts/dev-stack.sh) runs while
# this server does; pages served here sign in only there and load no Analytics. When this
# script stops (Ctrl+C, or a TERM to it), it stops only what its own start started — an
# emulator that was already running (another preview, a manual dev-stack.sh up) keeps running.
# DEV_STACK=0 serves the files alone (then nothing can sign in).
STACK="$SITE/scripts/dev-stack.sh"
if [[ "${DEV_STACK:-1}" != "0" ]]; then
  mkdir -p "$SITE/.dev"
  STACK_RECORD="$SITE/.dev/started-by-$$"
  : > "$STACK_RECORD"
  trap '"$STACK" stop-recorded "$STACK_RECORD"; rm -f "$STACK_RECORD"' EXIT
  trap 'exit 130' INT TERM
  DEV_STACK_RECORD="$STACK_RECORD" "$STACK" up
fi
# The server runs as a child, so a TERM to this script (not only Ctrl+C) stops it and the stack.
cargo run -q --manifest-path "$ROOT/Cargo.toml" -p serve-dir -- "$OUT" --bind 127.0.0.1 --port "$PORT" &
SERVER=$!
trap 'kill -TERM "$SERVER" 2>/dev/null || true; exit 130' INT TERM
wait "$SERVER"
