set -x
SUPPORT="$HOME/Library/Application Support/so.nessa.app"
swiftc -O verification/mac-app/hands.swift -o hands
tar -C /Applications -xzf out/Nessa.app.tar.gz
APP=/Applications/Nessa.app
find "$APP" -name '*.app'
for p in $(find "$APP" -name Info.plist -not -path '*/node_modules/*' | head -8); do echo "$p"; plutil -p "$p" | grep -E "CFBundle(Identifier|Name|DisplayName)|Usage"; done
codesign -dv "$APP" 2>&1
show() { screencapture -x s.png; sips -Z 900 -s format jpeg -s formatOptions 45 s.png --out s.jpg >/dev/null; echo "IMAGE $1 $(base64 -i s.jpg | tr -d '\n')"; }
words() { for p in $(pgrep -f "/Applications/Nessa.app/Contents/MacOS"); do echo "WORDS $1 $(ps -o command= -p "$p")"; ./hands read "$p" 2>/dev/null | grep -v "AXMenu" | head -150; done; }
ours() { ps -axo pid,ppid,etime,command | grep -iE "nessa" | grep -vE "grep|hands|work/_temp|look.sh" | cut -c1-240; }
log_lines() { for f in "$SUPPORT"/prod/host.log "$SUPPORT"/host.log "$HOME"/Library/Logs/so.nessa.app/host.log "$HOME"/Library/Logs/so.nessa.app/*/host.log; do [ -f "$f" ] && { echo "$f"; tail -60 "$f"; }; done; }
./hands watch 50 > windows.jsonl & W=$!
echo "OPEN $(perl -MTime::HiRes=time -e 'print int(time*1000)')"
open "$APP"
sleep 30
show first; words first; ours
find "$SUPPORT" "$HOME/Library/Logs" "$HOME/.nessa" -maxdepth 4 2>/dev/null | grep -i nessa | head -90
log_lines
M=$(pgrep -f "$APP/Contents/MacOS/Nessa" | head -1)
osascript -e 'tell application "Nessa" to quit'; sleep 12
echo AFTER QUIT; ours; log_lines | tail -15
S=$(find "$SUPPORT" -name settings.json | head -1); echo "$S"; cat "$S"
mkdir -p "$SUPPORT/prod"
node -e '
const fs=require("fs");const p=process.argv[1];let s={};try{s=JSON.parse(fs.readFileSync(p))}catch{}
s.onboarding={...(s.onboarding??{}),completed:true};fs.writeFileSync(p,JSON.stringify(s),{mode:0o600})' "${S:-$SUPPORT/prod/settings.json}"
open "$APP"; sleep 25
show done; words done; ours; log_lines | tail -25
G=$(pgrep -f "nessa server" | head -1); echo "GATEWAY $G"; launchctl list | grep nessa
[ -n "$G" ] && kill -9 "$G"
for i in $(seq 1 12); do sleep 2; echo "AFTER KILL $i $(pgrep -f 'nessa server' | tr '\n' ' ')"; words kill | grep -iE "connect|start|WORDS" | head -6; done
show killed
osascript -e 'tell application "System Events" to keystroke "," using command down'; sleep 5
show settings; words settings
log show --last 4m --predicate 'process == "tccd" AND eventMessage CONTAINS "so.nessa"' --style compact | cut -c1-300 | head -50
log show --last 4m --predicate 'process == "securityd" OR process == "SecurityAgent"' --style compact | grep -i nessa | cut -c1-300 | head -20
kill $W
cut -c1-260 windows.jsonl | grep -v '"Window Server"\|"Control Center"' | head -200
exit 0
