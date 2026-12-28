#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

corepack prepare pnpm@11.9.0 --activate

ds_root="/nessa"
ds="$ds_root/.claude/worktrees/imessage-composer-chat-ui"
ds_ref="main"

if [ ! -d "$ds_root" ]; then
  if ! mkdir -p "$ds_root" 2>/dev/null; then
    sudo mkdir -p "$ds_root"
    sudo chown "$(id -un):$(id -gn)" "$ds_root"
  fi
fi

ds_url="$(git -C "$repo_root" remote get-url origin \
  | sed 's#/nessa-agent\(\.git\)\{0,1\}$#/nessa_ui#')"

if [ ! -d "$ds/.git" ]; then
  rm -rf "$ds"
  git clone --depth 1 --branch "$ds_ref" "$ds_url" "$ds"
else
  git -C "$ds" remote set-url origin "$ds_url"
  if git -C "$ds" fetch --depth 1 origin "$ds_ref" 2>/dev/null; then
    git -C "$ds" checkout -q "$ds_ref"
    git -C "$ds" reset --hard "origin/$ds_ref"
  else
    echo "note: could not refresh $ds from origin; using existing checkout" >&2
  fi
fi

( cd "$ds" && pnpm install --filter "@nessa-ui/react..." --prefer-offline )

( cd "$repo_root" && pnpm install --prefer-offline )
