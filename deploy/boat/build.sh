#!/bin/sh
set -eu

usage="usage: BOAT_API_KEY=... build.sh <bucket> <prefix> <region> [image repository]"
bucket="${1:?$usage}"
prefix="${2:?$usage}"
region="${3:?$usage}"
repository="${4:-nessa/sandbox}"
api="${BOAT_BASE_URL:-https://boat.dev/api/v1}"
: "${BOAT_API_KEY:?$usage}"
for tool in docker aws curl jq git sha256sum; do
  command -v "$tool" > /dev/null || { echo "build.sh needs $tool" >&2; exit 1; }
done

here="$(cd "$(dirname "$0")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
work="$(mktemp -d)"
sandbox=""
object=""
cleanup() {
  if [ -n "$sandbox" ]; then
    boat DELETE "/sandboxes/$sandbox" > /dev/null || echo "delete the build sandbox $sandbox by hand" >&2
  fi
  if [ -n "$object" ]; then
    aws s3 rm --region "$region" "s3://$bucket/$object" > /dev/null || echo "remove s3://$bucket/$object by hand" >&2
  fi
  rm -rf "$work"
}
trap cleanup EXIT
(umask 077 && printf 'Authorization: Bearer %s\n' "$BOAT_API_KEY" > "$work/authorization")
unset BOAT_API_KEY

boat() {
  method="$1"
  path="$2"
  shift 2
  curl -fsS --max-time 660 -X "$method" -H "@$work/authorization" \
    -H 'Content-Type: application/json' "$@" "$api$path"
}

docker build -f "$root/deploy/sandbox-image/Dockerfile" -t nessa-sandbox:boat "$root"
digest="$(docker image inspect --format '{{.Id}}' nessa-sandbox:boat)"
case "$digest" in sha256:*) ;; *) echo "docker named no image id" >&2; exit 1 ;; esac
hex="${digest#sha256:}"
snapshot="nessa-sbx-$hex"
image="$repository@$digest"

container="$(docker create nessa-sandbox:boat)"
mkdir -p "$work/payload/usr/local/bin" "$work/payload/usr/local/lib" "$work/payload/opt"
docker cp "$container:/opt/nessa" "$work/payload/opt/nessa"
docker cp "$container:/usr/local/bin/nessa-sandbox-runner" "$work/payload/usr/local/bin/"
docker cp "$container:/usr/local/bin/node" "$work/payload/usr/local/bin/"
docker cp "$container:/usr/local/lib/node_modules" "$work/payload/usr/local/lib/node_modules"
docker rm "$container" > /dev/null
chmod 0755 "$work/payload" "$work/payload/usr" "$work/payload/usr/local" \
  "$work/payload/usr/local/bin" "$work/payload/usr/local/lib" "$work/payload/opt"
tar -czf "$work/payload.tar.gz" -C "$work/payload" --owner=0 --group=0 .
sum="$(sha256sum "$work/payload.tar.gz" | cut -d ' ' -f 1)"

object="${prefix}sandbox-images/$hex.tar.gz"
aws s3 cp --region "$region" "$work/payload.tar.gz" "s3://$bucket/$object" > /dev/null
url="$(aws s3 presign --region "$region" --expires-in 3600 "s3://$bucket/$object")"

name="nessa-image-build-$(printf '%s' "$hex" | cut -c 1-12)"
jq -n --arg name "$name" --arg build "$hex" \
  '{name: $name, labels: {nessa_image_build: ($build[0:63])}, type: "default", ttlSeconds: 7200}' \
  > "$work/create.json"
sandbox="$(boat POST /sandboxes -H "Idempotency-Key: $name" --data-binary "@$work/create.json" | jq -er '.sandbox.id')"

for _ in $(seq 1 120); do
  state="$(boat GET "/sandboxes/$sandbox" | jq -r '.sandbox.state // .state')"
  case "$state" in ready | idle | running) break ;; esac
  sleep 5
done
case "$state" in ready | idle | running) ;; *) echo "the build sandbox is $state" >&2; exit 1 ;; esac

for file in "$here/provision.sh" "$here/nessa-sandbox-boot" "$root/deploy/aws/ami/nessa-sandbox-runner.service"; do
  jq -n --arg path "/tmp/nessa-image/$(basename "$file")" --rawfile content "$file" \
    '{path: $path, content: $content}' > "$work/file.json"
  boat PUT "/sandboxes/$sandbox/files" --data-binary "@$work/file.json" > /dev/null
done

jq -n --arg url "$url" --arg sum "$sum" \
  '{command: ("sh /tmp/nessa-image/provision.sh " + ($url | @sh) + " " + $sum), user: "root", timeoutSeconds: 600}' \
  > "$work/command.json"
boat POST "/sandboxes/$sandbox/commands" --data-binary "@$work/command.json" > "$work/provisioned.json"
rm -f "$work/command.json"
if [ "$(jq -r '.exitCode' "$work/provisioned.json")" != 0 ]; then
  jq -r '.stdout, .stderr' "$work/provisioned.json" | tail -n 40 >&2
  echo "provisioning the build sandbox failed" >&2
  exit 1
fi

jq -n --arg sandbox "$sandbox" --arg name "$snapshot" '{sandboxId: $sandbox, name: $name}' > "$work/save.json"
boat POST /named-snapshots --data-binary "@$work/save.json" > /dev/null
for _ in $(seq 1 240); do
  status="$(boat GET "/named-snapshots/$snapshot" | jq -r '.snapshot.status')"
  case "$status" in ready | failed | error) break ;; esac
  sleep 5
done
if [ "$status" != ready ]; then
  echo "the named snapshot $snapshot is $status" >&2
  exit 1
fi

echo "Boat named snapshot $snapshot holds the sandbox image $image"
echo "Set the cell's sandbox image to: $image"
