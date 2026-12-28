stop_job() {
  local what="$1" pid="$2"
  [[ -n "${pid}" ]] || return 0
  [[ -n "${what}" ]] && echo "→ stopping ${what} (pid ${pid})"
  kill -TERM -"${pid}" 2>/dev/null || kill -TERM "${pid}" 2>/dev/null || true
  wait "${pid}" 2>/dev/null || true
}
