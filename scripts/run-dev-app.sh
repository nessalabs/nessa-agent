#!/usr/bin/env bash
set -euo pipefail
set -m

source "$(dirname "${BASH_SOURCE[0]}")/stop-job.sh"

app_pid=""
cleanup() {
  local app="${app_pid}"
  app_pid=""
  stop_job "" "${app}"
}
trap cleanup EXIT INT TERM

node "$(dirname "${BASH_SOURCE[0]}")/free-dev-port.mjs"

pnpm app &
app_pid=$!
wait "${app_pid}"
