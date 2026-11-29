#!/usr/bin/env bash
set -euo pipefail

[[ "${GITHUB_ACTIONS:-}" == true && "${RUNNER_ENVIRONMENT:-}" == github-hosted ]]
[[ "${GITHUB_REF:-}" == refs/heads/ci/scratch/nessa-1528-main-native && "$(uname -m)" == arm64 ]]
harness="${1:?native harness executable is required}"
dmg="${2:?DMG is required}"
installed=/Applications/Nessa.app
[[ ! -e "$installed" && ! -L "$installed" ]]
mount_info="$RUNNER_TEMP/nessa-native-attach.plist"
mount=""
trap 'if [[ -n "$mount" ]]; then hdiutil detach "$mount"; fi' EXIT

echo '::group::Verify and mount the ad-hoc DMG read-only'
hdiutil verify "$dmg"
printf 'dmg_sha256=%s\n' "$(shasum -a 256 "$dmg" | cut -d ' ' -f 1)"
hdiutil attach -readonly -nobrowse -noautoopen -plist "$dmg" > "$mount_info"
mount="$(python3 - "$mount_info" <<'PY'
import pathlib, plistlib, sys
with open(sys.argv[1], "rb") as f:
    info = plistlib.load(f)
mounts = [e["mount-point"] for e in info["system-entities"] if "mount-point" in e]
assert len(mounts) == 1 and pathlib.Path(mounts[0]).parent == pathlib.Path("/Volumes")
print(mounts[0])
PY
)"
mounted="$mount/Nessa.app"
[[ ! -L "$mounted" ]]
[[ "$(/usr/libexec/PlistBuddy -c 'Print CFBundleIdentifier' "$mounted/Contents/Info.plist")" == so.nessa.app ]]
executable="$(/usr/libexec/PlistBuddy -c 'Print CFBundleExecutable' "$mounted/Contents/Info.plist")"
[[ "$executable" =~ ^[a-zA-Z0-9_-]+$ ]]
[[ "$(lipo -archs "$mounted/Contents/MacOS/$executable")" == arm64 ]]
codesign --verify --deep --strict "$mounted"
codesign -dv "$mounted" 2>&1 | grep -Fx 'Signature=adhoc'
echo '::endgroup::'

echo '::group::Move via the actual mounted window'
open -n "$mounted"
"$harness" text "$mounted" 'Move Nessa to Applications to continue.'
"$harness" button "$mounted" Cancel
"$harness" button "$mounted" 'Move to Applications'
[[ ! -e "$installed" && ! -L "$installed" ]]
echo 'approved_mount_prompt_visible_before_copy=true'
"$harness" press "$mounted" 'Move to Applications'
"$harness" text "$mounted" 'Nessa is in Applications.'
[[ -d "$installed" && ! -L "$installed" ]]
codesign --verify --deep --strict "$installed"
source_hash="$(shasum -a 256 "$mounted/Contents/MacOS/$executable" | cut -d ' ' -f 1)"
installed_hash="$(shasum -a 256 "$installed/Contents/MacOS/$executable" | cut -d ' ' -f 1)"
[[ "$source_hash" == "$installed_hash" ]]
printf 'installed_executable_sha256=%s\n' "$installed_hash"
directory_identity="$(stat -f '%d:%i' "$installed")"
executable_identity="$(stat -f '%d:%i' "$installed/Contents/MacOS/$executable")"
"$harness" press "$mounted" Done
"$harness" exited "$mounted"
echo 'copy_published_and_signature_verified=true'
echo '::endgroup::'

echo '::group::Refuse an occupied Applications destination'
open -n "$mounted"
"$harness" press "$mounted" 'Move to Applications'
"$harness" text "$mounted" 'It wasn’t replaced.'
[[ "$(stat -f '%d:%i' "$installed")" == "$directory_identity" ]]
[[ "$(stat -f '%d:%i' "$installed/Contents/MacOS/$executable")" == "$executable_identity" ]]
[[ "$(shasum -a 256 "$installed/Contents/MacOS/$executable" | cut -d ' ' -f 1)" == "$installed_hash" ]]
codesign --verify --deep --strict "$installed"
"$harness" press "$mounted" Cancel
"$harness" exited "$mounted"
echo 'occupied_destination_preserved=true'
python3 - "$HOME/Library/Application Support/so.nessa.app/app-install-receipts" "$mounted" <<'PY_RECEIPTS'
import json, pathlib, sys
directory = pathlib.Path(sys.argv[1])
files = sorted(directory.glob("*.json"))
assert len(files) == 4
attempts = {}
for path in files:
    record = json.loads(path.read_text())
    assert record["initiator"] == "main-webview-install-command"
    assert record["destination"] == "/Applications/Nessa.app"
    assert record["source"]["bundle"]["path"] == sys.argv[2]
    attempts.setdefault(record["attempt"], []).append(record["effect"])
assert len(attempts) == 2
copies = []
for effects in attempts.values():
    assert sorted(effect["state"] for effect in effects) == ["intent", "settled"]
    copies.extend(effect["outcome"]["copy"]["state"] for effect in effects if effect["state"] == "settled")
assert sorted(copies) == ["existing", "published"]
print("matched_intent_and_outcome_receipts=true")
PY_RECEIPTS
echo '::endgroup::'

echo '::group::Relaunch the installed bundle'
hdiutil detach "$mount"
mount=""
open -n "$installed"
"$harness" text "$installed" 'Get started'
echo 'installed_onboarding_visible=true'
echo '::endgroup::'
