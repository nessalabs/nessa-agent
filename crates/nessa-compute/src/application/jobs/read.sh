set -eu
folder="$HOME/.nessa/jobs/$job"
if [ ! -d "$folder" ]; then
  echo none
  exit 0
fi
alive() {
  [ -e "$folder/pid" ] || return 1
  read -r status 2>/dev/null <"/proc/$(cat "$folder/pid")/stat" || return 1
  case "${status##*) }" in Z* | X*) return 1 ;; esac
}
if [ -e "$folder/code" ]; then
  state=ended
elif [ -e "$folder/stopped" ]; then
  state=stopped
elif alive; then
  state=running
elif [ -e "$folder/code" ]; then
  state=ended
else
  state=lost
fi
[ "$state" != ended ] || state="ended $(cat "$folder/code")"
size=0
[ ! -e "$folder/output" ] || size="$(($(wc -c <"$folder/output")))"
echo "$state $size"
[ ! -e "$folder/output" ] || tail -c "+$from" "$folder/output" | head -c "$most"
