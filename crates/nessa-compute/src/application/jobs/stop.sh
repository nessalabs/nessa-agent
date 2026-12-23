set -eu
folder="$HOME/.nessa/jobs/$job"
if [ ! -d "$folder" ]; then
  echo none
  exit 0
fi
if [ ! -e "$folder/code" ] && [ -e "$folder/pid" ]; then
  : >"$folder/stopped"
  leader="$(cat "$folder/pid")"
  kill -s TERM -- "-$leader" 2>/dev/null || true
  tries=0
  while kill -s 0 -- "-$leader" 2>/dev/null && [ "$tries" -lt 50 ]; do
    sleep 0.1
    tries=$((tries + 1))
  done
  kill -s KILL -- "-$leader" 2>/dev/null || true
fi
echo stopped
