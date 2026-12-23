if [ -e "$folder/code" ]; then
  state=ended
elif alive; then
  state=running
elif [ -e "$folder/code" ]; then
  state=ended
elif [ -e "$folder/stopped" ]; then
  state=stopped
else
  state=lost
fi
[ "$state" != ended ] || state="ended $(cat "$folder/code")"
size=0
[ ! -e "$folder/output" ] || size="$(($(wc -c <"$folder/output")))"
echo "$state $size"
[ ! -e "$folder/output" ] || tail -c "+$from" "$folder/output" | head -c "$most"
