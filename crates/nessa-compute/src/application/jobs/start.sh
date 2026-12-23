set -eu
root="$HOME/.nessa/jobs"
folder="$root/$job"
mkdir -p "$root"
chmod 700 "$HOME/.nessa" "$root"
made="$(mktemp -d "$root/.new.XXXXXX")"
cat >"$made/script"
if [ "$(($(wc -c <"$made/script")))" -ne "$size" ]; then
  rm -rf "$made"
  echo cut
  exit 0
fi
if mv -T "$made" "$folder" 2>/dev/null; then
  cd "$HOME"
  setsid sh -c '
    folder="$1"
    read -r status <"/proc/$$/stat"
    set -- ${status##*) }
    booted="$(cat /proc/sys/kernel/random/boot_id 2>/dev/null || echo none)"
    echo "$$ ${20:-0} $booted" >"$folder/pid.new"
    mv "$folder/pid.new" "$folder/pid"
    [ ! -e "$folder/stopped" ] || exit 0
    sh "$folder/script" >"$folder/output" 2>&1
    echo "$?" >"$folder/code.new"
    mv "$folder/code.new" "$folder/code"
  ' nessa-job "$folder" </dev/null >/dev/null 2>&1 &
elif cmp -s "$made/script" "$folder/script"; then
  rm -rf "$made"
else
  rm -rf "$made"
  echo differs
  exit 0
fi
tries=0
while [ ! -e "$folder/pid" ] && [ "$tries" -lt 100 ]; do
  sleep 0.1
  tries=$((tries + 1))
done
if [ -e "$folder/pid" ]; then echo started; else echo lost; fi
