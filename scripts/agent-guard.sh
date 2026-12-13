#!/usr/bin/env bash
# Shared agent guard (W3.3).
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

refuse_shell() {
  local cmd="${1:-}"
  case "$cmd" in
    *firebase\ deploy*|*gcloud\ run\ deploy*|*aws\ ecs\ update-service*|*git\ push\ --force*|*git\ push\ -f*|*git\ push\ origin\ main*|*git\ push\ -u\ origin\ main*)
      echo "agent-guard: refused" >&2
      return 1
      ;;
  esac
  return 0
}

refuse_read() {
  local path="${1:-}"
  case "$path" in
    *.env|*/.env|*/.env.*|*.jks|*.password|*Internal/stripe*|*Internal/paddle*|apps/wadhu-connect/.env)
      echo "agent-guard: refused read" >&2
      return 1
      ;;
  esac
  return 0
}

case "${1:-}" in
  refuse-shell) refuse_shell "${2:-}" ;;
  refuse-read) refuse_read "${2:-}" ;;
  session-end) "$ROOT/scripts/check.sh" ;;
  *) echo "usage: $0 refuse-shell|refuse-read|session-end" >&2; exit 2 ;;
esac
