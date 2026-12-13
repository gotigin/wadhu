#!/usr/bin/env bash
# Pull-request / agent gate for Wadhu.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

PASS=0
step() {
  local name="$1"
  shift
  echo "==> $name"
  if "$@"; then
    echo "PASS $name"
    PASS=$((PASS + 1))
  else
    echo "FAIL $name"
    echo "SUMMARY FAIL ($PASS passed before failure)"
    exit 1
  fi
}

step "bash -n tracked scripts" bash -c '
  fail=0
  while IFS= read -r f; do
    bash -n "$f" || fail=1
  done < <(git ls-files "*.sh")
  exit "$fail"
'

if [[ ! -d "$ROOT/vendor/makepad/widgets" ]]; then
  step "setup-makepad" "$ROOT/scripts/setup-makepad.sh"
fi

# Production `.env` is for Cloud Run deploy only. Development / tests use
# `.env.development` (and the committed example). `dev_flow` asserts a
# production-shaped `.env` beside the app is never read as config.
step "wadhu-connect dev_flow" cargo test -p wadhu-connect --test dev_flow

if cargo metadata --no-deps --format-version 1 2>/dev/null | grep -q '"name":"wadhu-sms-gateway"'; then
  step "sms-gateway tests" cargo test -p wadhu-sms-gateway
fi
if cargo metadata --no-deps --format-version 1 2>/dev/null | grep -q '"name":"wadhu-sms-client"'; then
  step "sms-client tests" cargo test -p wadhu-sms-client
fi

step "warnings check" ./scripts/check-warnings.sh
step "independence" ./scripts/check-independence.sh

step "vendor/makepad not modified" bash -c '
  if git diff --name-only origin/main...HEAD 2>/dev/null | grep -q "^vendor/makepad"; then
    echo "FAIL: commits must not modify vendor/makepad; use patches/" >&2
    exit 1
  fi
  exit 0
'

echo "SUMMARY PASS ($PASS steps)"
