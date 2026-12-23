[ -e "$folder/code" ] || : >"$folder/stopped"
for signal in TERM KILL; do
  alive || break
  kill -s "$signal" -- "-$leader" 2>/dev/null || true
  tries=0
  while alive && [ "$tries" -lt 50 ]; do
    sleep 0.1
    tries=$((tries + 1))
  done
done
if alive; then echo alive; else echo stopped; fi
