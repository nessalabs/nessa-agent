set -eu
folder="$HOME/.nessa/jobs/$job"
if [ ! -d "$folder" ]; then
  echo none
  exit 0
fi
leader=0
alive() {
  [ -e "$folder/pid" ] || return 1
  read -r leader began booted <"$folder/pid"
  [ "$booted" = "$(cat /proc/sys/kernel/random/boot_id 2>/dev/null || echo none)" ] || return 1
  found=no
  for stat in /proc/[0-9]*/stat; do
    read -r status 2>/dev/null <"$stat" || continue
    pid="${status%% *}"
    set -- ${status##*) }
    if [ "$pid" = "$leader" ] && [ "${20:-0}" != "$began" ]; then return 1; fi
    case "${1:-X}" in Z | X) continue ;; esac
    if [ "${3:-}" = "$leader" ]; then found=yes; fi
  done
  [ "$found" = yes ]
}
