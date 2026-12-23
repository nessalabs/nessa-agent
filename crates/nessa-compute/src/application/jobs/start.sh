set -eu
root="$HOME/.nessa/jobs"
folder="$root/$job"
mkdir -p "$root"
chmod 700 "$HOME/.nessa" "$root"
made="$(mktemp -d "$root/.new.XXXXXX")"
cat >"$made/script"
if mv -T "$made" "$folder" 2>/dev/null; then
  cd "$HOME"
  setsid sh -c '
    echo "$$" >"$1/pid.new"
    mv "$1/pid.new" "$1/pid"
    sh "$1/script" >"$1/output" 2>&1
    echo "$?" >"$1/code.new"
    mv "$1/code.new" "$1/code"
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
