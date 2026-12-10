#!/usr/bin/env bash
# Dev = local, release = production (docs/DEV.md § Dev = local, release = production).
#
#   ./scripts/check-dev-endpoints.sh                    sources + release artifacts; builds
#                                                       Connect for production first
#   ./scripts/check-dev-endpoints.sh --no-build         sources + release artifacts already built
#   ./scripts/check-dev-endpoints.sh --artifact PATH    also scan PATH (a binary, a folder, an
#                                                       .apk/.aab) as a release artifact; repeatable
#
# 1. Sources: code and config under apps/ crates/ tools/ templates/ scripts/ (not *.md, not
#    docs/ or assets/ folders, not this script; git-ignored files such as .env are never read):
#    - Meta's and Connect's production hosts (connect.wadhu.com, graph.facebook.com,
#      connect.facebook.net) appear only in the dev/prod switch files allowed below;
#    - development-only endpoints (10.0.2.2 = the Android emulator's host, the :3847 local
#      Connect origin, the fake Graph base 127.0.0.1:3848) appear only in dev-only files;
#    - the Connect image is built with WADHU_ENV=production.
#    sites/ is not scanned: site pages switch by host (sites/_shared/client/dev-mode.js).
# 2. Release artifacts: the Connect binary built with WADHU_ENV=production plus what its image
#    ships (apps/wadhu-connect/public/, the Dockerfile's runtime env), and release packages in
#    dist/ (native libs in .apk/.aab, .so, .exe, .dll, ELF executables; *-dev folders skipped).
#    None may contain 10.0.2.2, the :3847 dev origin or the fake Graph base, nor any loopback or
#    any-address host:port except the on-device LAN defaults (SMS Gateway API :18765, Bluetooth
#    framing lab :18766, LAN discovery :18767; :0 = an ephemeral port).
#
# Exit 1 on any finding.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"
SELF="scripts/check-dev-endpoints.sh"

BUILD=1
EXTRA_ARTIFACTS=()
while [[ $# -gt 0 ]]; do
  case "$1" in
    --no-build) BUILD=0 ;;
    --artifact)
      [[ $# -ge 2 ]] || { echo "--artifact needs a path" >&2; exit 2; }
      EXTRA_ARTIFACTS+=("$2")
      shift
      ;;
    -h | --help)
      sed -n '2,8p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *) echo "unknown argument: $1 (try --help)" >&2; exit 2 ;;
  esac
  shift
done

for tool in rg strings unzip; do
  command -v "$tool" >/dev/null 2>&1 || { echo "need '$tool' on PATH" >&2; exit 2; }
done

fail=0
finding() { printf '  FAIL %s\n' "$*" >&2; fail=1; }
note() { printf '  ok   %s\n' "$*"; }

# --- 1. Sources ---------------------------------------------------------------------------

# host <TAB> file allowed to name it (the dev/prod switch: production defaults and the code
# that picks them by build mode).
PROD_HOST_ALLOW=$'connect.wadhu.com\tapps/wadhu-connect/public/index.html
connect.wadhu.com\tapps/wadhu-connect/Dockerfile
connect.wadhu.com\tapps/wadhu-connect/scripts/deploy-cloudrun.sh
connect.wadhu.com\tapps/wadhu-connect/.env.example
graph.facebook.com\tapps/wadhu-connect/src/config.rs
connect.facebook.net\tapps/wadhu-connect/src/config.rs'
PROD_HOSTS=(connect.wadhu.com graph.facebook.com connect.facebook.net)

# Development-only files (never compiled into or shipped with a release).
DEV_ONLY_GLOBS=(
  'tools/*-dev/*'
  'apps/*/tests/*'
  'crates/*/tests/*'
  'apps/wadhu-connect/.env.development.example'
  'apps/wadhu-connect/src/fake_graph/*'
  'apps/wadhu-connect/dev/*'
)
DEV_ENDPOINT_RE='10\.0\.2\.2|:3847\b|(127\.0\.0\.1|localhost):3848\b'

list_sources() {
  if git -C "$ROOT" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
    git -C "$ROOT" ls-files -co --exclude-standard -- apps crates tools templates scripts
  else
    # No git (e.g. a scratch copy): never read .env files other than committed templates.
    find apps crates tools templates scripts -type f \
      -not -path '*/target/*' -not -path '*/node_modules/*' \
      -not -name '.env' -not \( -name '.env.*' -not -name '*.example' \) | sort
  fi | rg -v '(\.md$|(^|/)docs/|(^|/)assets/|\.(png|jpe?g|webp|ico|gif|pdf|mp4|ttf|otf|woff2?|jks|keystore|zip)$)' \
     | rg -vx -F "$SELF" || true
}

mapfile -t SOURCES < <(list_sources)
echo "Sources (${#SOURCES[@]} files under apps/ crates/ tools/ templates/ scripts/)"

prod_host_allowed() { # host file
  local line
  while IFS= read -r line; do
    [[ "$line" == "$1"$'\t'"$2" ]] && return 0
  done <<<"$PROD_HOST_ALLOW"
  return 1
}

dev_only_file() { # file
  local g
  for g in "${DEV_ONLY_GLOBS[@]}"; do
    # shellcheck disable=SC2053 # glob match on purpose
    [[ "$1" == $g ]] && return 0
  done
  return 1
}

# rg over the source list; prints file:line:text for each match.
grep_sources() { # rg-args...
  [[ ${#SOURCES[@]} -gt 0 ]] || return 0
  printf '%s\0' "${SOURCES[@]}" | xargs -0 rg -n --no-heading --with-filename "$@" -- 2>/dev/null || true
}

src_findings=0
for host in "${PROD_HOSTS[@]}"; do
  while IFS= read -r hit; do
    [[ -n "$hit" ]] || continue
    file="${hit%%:*}"
    prod_host_allowed "$host" "$file" && continue
    finding "$host outside the dev/prod switch files: ${hit:0:200}"
    src_findings=1
  done < <(grep_sources -F "$host")
done
while IFS= read -r hit; do
  [[ -n "$hit" ]] || continue
  file="${hit%%:*}"
  dev_only_file "$file" && continue
  finding "development-only endpoint outside dev-only files: ${hit:0:200}"
  src_findings=1
done < <(grep_sources -e "$DEV_ENDPOINT_RE")
[[ $src_findings -eq 0 ]] && note "production hosts only in switch files; dev endpoints only in dev-only files"

DOCKERFILE=apps/wadhu-connect/Dockerfile
if [[ -f "$DOCKERFILE" ]]; then
  if awk '/^FROM /{stage++} stage==1 && /^ENV WADHU_ENV=production/{ok=1} END{exit !ok}' "$DOCKERFILE"; then
    note "$DOCKERFILE builds with WADHU_ENV=production"
  else
    finding "$DOCKERFILE must set ENV WADHU_ENV=production in its build stage (release = production)"
  fi
fi
for f in apps/wadhu-connect/env/development.env apps/wadhu-connect/env/production.env; do
  [[ -f "$f" ]] || finding "missing $f (Connect build-mode signal)"
done

# --- 2. Release artifacts -----------------------------------------------------------------

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
ALLOWED_LOCAL_PORTS=" 0 18765 18766 18767 "

# Scans text (strings of a binary, or a text file) for dev endpoints. label = what it is.
scan_text() { # label textfile
  local label="$1" text="$2" bad=0 hit port
  if rg -q -e '10\.0\.2\.2' "$text"; then
    finding "$label contains 10.0.2.2 (Android emulator → dev host)"; bad=1
  fi
  if rg -q -e ':3847([^0-9]|$)' "$text"; then
    finding "$label contains the :3847 local Connect origin"; bad=1
  fi
  while IFS= read -r hit; do
    [[ -n "$hit" ]] || continue
    port="${hit##*:}"
    [[ "$ALLOWED_LOCAL_PORTS" == *" $port "* ]] && continue
    if [[ "$port" == 3848 ]]; then
      finding "$label contains the fake Graph base ($hit)"
    else
      finding "$label contains a local endpoint $hit (allowed: on-device LAN ports${ALLOWED_LOCAL_PORTS% })"
    fi
    bad=1
  done < <(rg -o --no-filename -e '(127\.0\.0\.1|localhost|0\.0\.0\.0|\[::1\]):[0-9]+' "$text" | sort -u)
  [[ $bad -eq 0 ]] && note "$label: no development endpoints"
  return 0
}

scan_binary() { # label file
  local out="$TMP/strings.$RANDOM"
  strings -a -n 4 "$2" >"$out"
  scan_text "$1" "$out"
}

is_elf() { [[ "$(head -c 4 "$1" 2>/dev/null | od -An -c | tr -d ' ')" == '177ELF' ]]; }

scan_package_file() { # file
  local f="$1" dir n=0 so
  case "$f" in
    *.apk | *.aab)
      dir="$TMP/zip.$RANDOM"
      mkdir -p "$dir"
      unzip -o -q "$f" 'lib/*' 'base/lib/*' -d "$dir" >/dev/null 2>&1 || true
      while IFS= read -r -d '' so; do
        scan_binary "$f!${so#"$dir"/}" "$so"
        n=$((n + 1))
      done < <(find "$dir" -name '*.so' -print0)
      [[ $n -gt 0 ]] || finding "$f: no native libraries found to scan"
      ;;
    *.so | *.exe | *.dll) scan_binary "$f" "$f" ;;
    *.msi) printf '  warn %s not inspected (compressed); scan the staged dist/<app>-windows/ folder\n' "$f" ;;
    *) if [[ -x "$f" ]] && is_elf "$f"; then scan_binary "$f" "$f"; fi ;;
  esac
}

scan_path() { # file-or-dir
  local p="$1" f
  if [[ -d "$p" ]]; then
    while IFS= read -r -d '' f; do scan_package_file "$f"; done < <(find "$p" -type f -print0 | sort -z)
  elif [[ -f "$p" ]]; then
    case "$p" in
      *.apk | *.aab | *.so | *.exe | *.dll | *.msi) scan_package_file "$p" ;;
      *) scan_binary "$p" "$p" ;;
    esac
  else
    finding "no such artifact: $p"
  fi
}

echo "Release artifacts"
# shellcheck source=cargo-target-dir.sh
source "$ROOT/scripts/cargo-target-dir.sh"
if [[ $BUILD -eq 1 ]]; then
  echo "  build WADHU_ENV=production cargo build --release -p wadhu-connect --bin wadhu-connect"
  if ! WADHU_ENV=production cargo build --release -p wadhu-connect --bin wadhu-connect --quiet; then
    finding "production build of wadhu-connect failed"
  fi
fi
CONNECT_BIN="$(cargo_target_dir)/release/wadhu-connect"
if [[ -f "$CONNECT_BIN" ]]; then
  strings -a -n 4 "$CONNECT_BIN" >"$TMP/connect.strings"
  if rg -q -F 'com.wadhu.connect.debug' "$TMP/connect.strings"; then
    if [[ $BUILD -eq 1 ]]; then
      finding "$CONNECT_BIN is a development build (WADHU_ENV was not production)"
    else
      printf '  warn %s is a development build; run without --no-build to check a production one\n' "$CONNECT_BIN"
    fi
  else
    scan_text "Connect release binary ($CONNECT_BIN)" "$TMP/connect.strings"
  fi
elif [[ $BUILD -eq 1 ]]; then
  finding "no $CONNECT_BIN after the build"
else
  printf '  warn no %s (run without --no-build to build and check it)\n' "$CONNECT_BIN"
fi

# What the Connect image ships next to the binary.
if [[ -d apps/wadhu-connect/public ]]; then
  : >"$TMP/public.txt"
  while IFS= read -r -d '' f; do
    if rg -q -e '.' "$f" 2>/dev/null; then cat "$f" >>"$TMP/public.txt"; fi
  done < <(find apps/wadhu-connect/public -type f \( -name '*.html' -o -name '*.js' -o -name '*.css' -o -name '*.json' -o -name '*.txt' \) -print0)
  scan_text "Connect image public/ (apps/wadhu-connect/public)" "$TMP/public.txt"
fi
if [[ -f "$DOCKERFILE" ]]; then
  awk '/^FROM /{stage++} stage>=2' "$DOCKERFILE" >"$TMP/runtime.env"
  scan_text "Connect image runtime env ($DOCKERFILE)" "$TMP/runtime.env"
fi

shopt -s nullglob
for d in dist/*/; do
  name="$(basename "$d")"
  if [[ "$name" == *-dev ]]; then
    printf '  skip %s (development package)\n' "$d"
    continue
  fi
  scan_path "${d%/}"
done
for p in "${EXTRA_ARTIFACTS[@]}"; do
  scan_path "$p"
done

if [[ $fail -ne 0 ]]; then
  echo "Dev/release endpoint check FAILED (docs/DEV.md § Dev = local, release = production)." >&2
  exit 1
fi
echo "Dev/release endpoint check passed."
