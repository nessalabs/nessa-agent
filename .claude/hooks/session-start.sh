#!/usr/bin/env bash
set -euo pipefail
[ "${CLAUDE_CODE_REMOTE:-}" = true ] || exit 0
repository=${CLAUDE_PROJECT_DIR:?}
cloud_root=${NESSA_CLOUD_ROOT:-/opt/nessa-cloud}
log=$(mktemp -t nessa-cloud-startup.XXXXXX.log)
if bash "$repository/scripts/cloud-startup.sh" setup "$repository" > "$log" 2>&1; then
  if [ -n "${CLAUDE_ENV_FILE:-}" ]; then cat "$cloud_root/env.sh" >> "$CLAUDE_ENV_FILE"; fi
  echo "Cloud tools prepared (scripts/cloud-startup.sh): $(tail -n 1 "$log")"
  grep -F 'WebKit checks cannot run' "$log" || true
else
  status=$?
  echo "Cloud tool preparation failed (exit $status); its output is in $log:"
  tail -n 20 "$log"
fi
