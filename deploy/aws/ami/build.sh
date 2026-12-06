#!/bin/sh
# Builds the sandbox AMI from the current commit and tags it with the image
# it holds, which is how the EC2 provider finds it (tag nessa_image). Needs
# packer, the aws CLI and credentials that may run the build.
#
#   deploy/aws/ami/build.sh <region> <deployment> [image repository]
set -eu

region="${1:?usage: build.sh <region> <deployment> [image repository]}"
deployment="${2:?usage: build.sh <region> <deployment> [image repository]}"
repository="${3:-nessa/sandbox}"

here="$(cd "$(dirname "$0")" && pwd)"
root="$(git -C "$here" rev-parse --show-toplevel)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

git -C "$root" archive --format=tar.gz -o "$work/source.tar.gz" HEAD

packer init "$here/sandbox.pkr.hcl"
packer build \
  -var "region=$region" \
  -var "deployment=$deployment" \
  -var "source_archive=$work/source.tar.gz" \
  -var "image_id_file=$work/image-id" \
  -var "subnet_id=${NESSA_AMI_SUBNET:-}" \
  -machine-readable "$here/sandbox.pkr.hcl" | tee "$work/packer.log"

ami="$(awk -F, '$3 == "artifact" && $5 == "id" { split($6, part, ":"); print part[2] }' "$work/packer.log" | tail -n 1)"
digest="$(tr -d '[:space:]' < "$work/image-id")"
case "$ami" in ami-*) ;; *) echo "packer named no AMI" >&2; exit 1 ;; esac
case "$digest" in sha256:*) ;; *) echo "the build wrote no image id" >&2; exit 1 ;; esac

image="$repository@$digest"
aws ec2 create-tags --region "$region" --resources "$ami" \
  --tags "Key=nessa_image,Value=$image"

echo "AMI $ami holds the sandbox image $image"
echo "Set the cell's sandbox image to: $image"
