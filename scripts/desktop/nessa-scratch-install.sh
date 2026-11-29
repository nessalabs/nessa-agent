#!/usr/bin/env bash
set -euo pipefail

[[ "${GITHUB_ACTIONS:-}" == true && "${RUNNER_ENVIRONMENT:-}" == github-hosted ]]
[[ "${GITHUB_REF:-}" == refs/heads/ci/scratch/nessa-1530-native && "$(uname -m)" == arm64 ]]
harness="${1:?native harness executable is required}"
dmg="${2:?DMG is required}"
installed=/Applications/Nessa.app
[[ ! -e "$installed" && ! -L "$installed" ]]
mount_info="$RUNNER_TEMP/nessa-native-attach.plist"
mount=""
trap 'if [[ -n "$mount" ]]; then hdiutil detach "$mount"; fi' EXIT

echo '::group::Verify and mount the ad-hoc DMG read-only'
hdiutil verify "$dmg"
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
"$harness" press "$mounted" 'Move to Applications'
"$harness" text "$mounted" 'Nessa is in Applications.'
[[ -d "$installed" && ! -L "$installed" ]]
codesign --verify --deep --strict "$installed"
source_hash="$(shasum -a 256 "$mounted/Contents/MacOS/$executable" | cut -d ' ' -f 1)"
installed_hash="$(shasum -a 256 "$installed/Contents/MacOS/$executable" | cut -d ' ' -f 1)"
[[ "$source_hash" == "$installed_hash" ]]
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
echo '::endgroup::'

echo '::group::Relaunch the installed bundle'
hdiutil detach "$mount"
mount=""
open -n "$installed"
"$harness" text "$installed" 'Get started'
echo 'installed_onboarding_visible=true'
echo '::endgroup::'
