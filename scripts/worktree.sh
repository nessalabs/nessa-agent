#!/usr/bin/env bash

set -euo pipefail

script_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"

git_common="$(git -C "$script_root" rev-parse --git-common-dir 2>/dev/null || true)"
[[ -n "$git_common" ]] || { printf '%s\n' "not a git checkout: $script_root" >&2; exit 1; }
[[ "$git_common" = /* ]] || git_common="$script_root/$git_common"
repo_root="$(cd "$git_common/.." && pwd -P)"
repo_name="$(basename "$repo_root")"
parent="$(dirname "$repo_root")"

die() { printf '%s\n' "$*" >&2; exit 1; }

usage() {
  cat >&2 <<'USAGE'
usage: ./scripts/worktree.sh <command> [name]

  create <name>   New branch <name> in a sibling worktree, ready to build
  remove <name>   Delete that worktree (the branch is kept)
  isolate         Replace this checkout's old shared target link with an empty,
                  checkout-owned target directory; shared artifacts are kept
  clean           Rebuild this checkout's crates only, keeping dependencies
  list            Show every worktree
  path <name>     Where that branch's worktree is, or would be
  claude-hook     Not for people. Claude Code's WorktreeCreate and
  claude-hook-remove
                  WorktreeRemove hooks, wired up in .claude/settings.json, so
                  the worktrees it makes for itself use isolated build output
                  and are cleaned up after.

<name> is a slug: letters, digits, dash, underscore, slash.
USAGE
  exit 1
}

check_name() {
  [[ -n "${1:-}" ]] || usage
  [[ "$1" =~ ^[A-Za-z0-9_/-]+$ ]] || die "invalid name '$1': use letters, digits, - _ /"
}

check_hook_name() {
  local name="$1" segment
  local -a segments=()
  [[ -n "$name" ]] || die "WorktreeCreate: empty name"
  [[ "$name" != -* ]] || die "WorktreeCreate: name may not start with a dash: $name"
  [[ "$name" != */ ]] || die "WorktreeCreate: name may not end with a slash: $name"
  [[ "$name" != *$'\n'* ]] || die "WorktreeCreate: name may not contain a newline"
  IFS=/ read -ra segments <<< "$name"
  for segment in "${segments[@]}"; do
    [[ -n "$segment" ]] || die "WorktreeCreate: empty path segment in name: $name"
    [[ "$segment" != . && "$segment" != .. ]] \
      || die "WorktreeCreate: name may not contain a '.' or '..' segment: $name"
    [[ "$segment" =~ ^[A-Za-z0-9._-]{1,64}$ ]] \
      || die "WorktreeCreate: segment '$segment' is not a worktree name: $name"
  done
}

worktree_path() { printf '%s/%s-%s' "$parent" "$repo_name" "${1//\//.}"; }

hook_field() {
  node -e '
    let raw = ""
    process.stdin.on("data", (chunk) => (raw += chunk))
    process.stdin.on("end", () => {
      try {
        const value = JSON.parse(raw)[process.argv[1]]
        if (typeof value === "string") process.stdout.write(value)
      } catch {}
    })
  ' "$1"
}

default_base() {
  local ref
  ref="$(git -C "$repo_root" symbolic-ref --quiet refs/remotes/origin/HEAD 2>/dev/null || true)"
  if [[ -n "$ref" ]] && git -C "$repo_root" rev-parse --verify --quiet "$ref" >/dev/null; then
    printf '%s\n' "$ref"
    return 0
  fi
  for ref in refs/remotes/origin/main refs/remotes/origin/master; do
    if git -C "$repo_root" rev-parse --verify --quiet "$ref" >/dev/null; then
      printf '%s\n' "$ref"
      return 0
    fi
  done
  printf 'HEAD\n'
}


worktree_for_branch() {
  git -C "$repo_root" worktree list --porcelain | awk -v want="refs/heads/$1" '
    /^worktree /  { path = substr($0, 10) }
    /^branch /    { if (!found && substr($0, 8) == want) { answer = path; found = 1 } }
    END           { if (found) print answer }
  '
}

is_registered_worktree() {
  git -C "$repo_root" worktree list --porcelain | awk -v want="$1" '
    /^worktree /  { if (substr($0, 10) == want) found = 1 }
    END           { exit(found ? 0 : 1) }
  '
}

branch_at_worktree() {
  git -C "$repo_root" worktree list --porcelain | awk -v want="$1" '
    /^worktree /  { path = substr($0, 10) }
    /^branch /    { if (!found && path == want) { sub("^refs/heads/", "", $2); answer = $2; found = 1 } }
    END           { if (found) print answer }
  '
}

ensure_local_target() {
  local path="$1" target="$1/target"
  if [[ -L "$target" ]]; then
    echo "→ $target is a symbolic link; refusing shared or foreign build output" >&2
    echo "  run 'just worktree isolate' from that checkout first" >&2
    return 1
  fi
  if [[ -e "$target" && ! -d "$target" ]]; then
    echo "→ $target exists and is not a directory; refusing to replace it" >&2
    return 1
  fi
  mkdir -p "$target"
}

cmd_isolate() {
  local target="$script_root/target" former_shared="$repo_root/target"
  is_registered_worktree "$script_root" \
    || die "$script_root is not a registered worktree"

  if [[ -L "$target" ]]; then
    [[ "$(readlink "$target")" == "$former_shared" ]] \
      || die "$target points somewhere other than the former shared target; leaving it unchanged"
    rm -f "$target"
    mkdir "$target"
    echo "isolated $target; kept $former_shared unchanged"
    return 0
  fi
  if [[ -d "$target" ]]; then
    echo "$target is already checkout-owned"
    return 0
  fi
  [[ ! -e "$target" ]] || die "$target exists and is not a directory; leaving it unchanged"
  mkdir "$target"
  echo "created checkout-owned $target"
}

cmd_create() {
  check_name "${1:-}"
  local branch="$1" path base
  path="$(worktree_path "$branch")"

  [[ -e "$path" ]] && die "already exists: $path"
  git -C "$repo_root" show-ref --quiet --verify "refs/heads/$branch" \
    && die "branch '$branch' already exists — use it, or pick another name"

  base="$(default_base)"
  echo "→ worktree $path (branch $branch from $base)"
  git -C "$repo_root" worktree add --no-track -b "$branch" "$path" "$base" >/dev/null

  ensure_local_target "$path"

  echo "→ pnpm install"
  (cd "$path" && pnpm install --prefer-offline >/dev/null)

  cat <<EOF

Ready:

  cd $path
  export NESSA_STAGE=dev
  export NESSA_INSTANCE=${branch//\//-}
  pnpm app

Local data for this worktree lands under the app config dir at
dev-\$NESSA_INSTANCE (see docs/adr/done/0005-stage-scoped-local-data.md).

EOF
}

cmd_claude_hook() {
  local payload name dir branch existing occupant base
  payload="$(cat)"
  name="$(printf '%s' "$payload" | hook_field name)"
  [[ -n "$name" ]] || die "WorktreeCreate: no .name in: $payload"
  check_hook_name "$name"

  dir="$repo_root/.claude/worktrees/$name"
  branch="worktree-$name"

  if [[ -e "$dir" ]]; then
    is_registered_worktree "$dir" \
      || die "$dir exists but git does not know it as a worktree.
Remove it and let this recreate it, or pick another name."
    occupant="$(branch_at_worktree "$dir")"
    echo "→ reusing $dir (on ${occupant:-a detached HEAD})" >&2
    ensure_local_target "$dir"
    printf '%s\n' "$dir"
    return 0
  fi

  existing="$(worktree_for_branch "$branch")"
  if [[ -n "$existing" ]]; then
    if [[ -d "$existing" ]]; then
      echo "→ reusing $existing (branch $branch is checked out there)" >&2
      ensure_local_target "$existing"
      printf '%s\n' "$existing"
      return 0
    fi
    echo "→ pruning the registry entry for the deleted $existing" >&2
    git -C "$repo_root" worktree prune >&2
  fi

  mkdir -p "$(dirname "$dir")"
  if git -C "$repo_root" show-ref --quiet --verify "refs/heads/$branch"; then
    echo "→ worktree $dir (existing branch $branch)" >&2
    git -C "$repo_root" worktree add "$dir" "$branch" >&2
  else
    base="$(default_base)"
    echo "→ worktree $dir (new branch $branch from $base)" >&2
    git -C "$repo_root" worktree add --no-track -b "$branch" "$dir" "$base" >&2
  fi

  ensure_local_target "$dir"

  if ! (cd "$dir" && pnpm install --prefer-offline >&2); then
    echo "→ pnpm install failed; run it in $dir before building the frontend" >&2
  fi

  printf '%s\n' "$dir"
}

cmd_claude_hook_remove() {
  local payload dir branch
  payload="$(cat)"
  dir="$(printf '%s' "$payload" | hook_field worktree_path)"
  [[ -n "$dir" ]] || die "WorktreeRemove: no .worktree_path in: $payload"
  while [[ "$dir" == */ && "$dir" != / ]]; do dir="${dir%/}"; done
  [[ -e "$dir" ]] || return 0
  dir="$(cd "$dir" && pwd -P)"

  branch="$(branch_at_worktree "$dir")"
  if [[ -z "$branch" && "$dir" == "$repo_root/.claude/worktrees/"* ]]; then
    branch="worktree-${dir#"$repo_root/.claude/worktrees/"}"
    git -C "$repo_root" show-ref --quiet --verify "refs/heads/$branch" || branch=""
  fi
  if [[ -L "$dir/target" ]]; then
    rm -f "$dir/target"
  fi
  git -C "$repo_root" worktree remove --force "$dir" >&2
  local owned="$repo_root/.claude/worktrees" inner
  if [[ "$dir" == "$owned"/* ]]; then
    inner="$(dirname "${dir#"$owned/"}")"
    if [[ "$inner" != "." ]]; then
      (cd "$owned" && rmdir -p "$inner" 2>/dev/null) || true
    fi
  fi

  if [[ "$branch" == worktree-* ]]; then
    local base
    base="$(default_base)"
    if git -C "$repo_root" merge-base --is-ancestor "refs/heads/$branch" "$base" 2>/dev/null; then
      git -C "$repo_root" branch -D "$branch" >&2 \
        || echo "→ could not delete branch $branch" >&2
    else
      echo "→ keeping branch $branch; it has commits $base does not" >&2
    fi
  fi
}

cmd_path() {
  local derived=""
  [[ "${1:-}" == --derived ]] && { derived=yes; shift; }
  check_name "${1:-}"
  local path
  if [[ -z "$derived" ]]; then
    path="$(worktree_for_branch "$1")"
  fi
  [[ -n "${path:-}" ]] || path="$(worktree_path "$1")"
  printf '%s\n' "$path"
}

cmd_remove() {
  check_name "${1:-}"
  local path
  path="$(worktree_for_branch "$1")"
  [[ -n "$path" ]] || path="$(worktree_path "$1")"
  [[ -d "$path" ]] || die "no worktree for '$1' (looked at $path)"

  if [[ -L "$path/target" ]]; then
    rm -f "$path/target"
  fi
  git -C "$repo_root" worktree remove --force "$path"
  echo "removed $path (branch '$1' kept)"
}

cmd_clean() {
  local effective_target
  effective_target="$({
    cd "$script_root"
    cargo metadata --no-deps --format-version 1
  } | node -e '
    let raw = ""
    process.stdin.on("data", (chunk) => (raw += chunk))
    process.stdin.on("end", () => {
      const target = JSON.parse(raw).target_directory
      if (typeof target !== "string" || target.length === 0) process.exit(1)
      process.stdout.write(target)
    })
  ')" || die "could not resolve Cargo's effective target directory; nothing was cleaned"

  [[ "$effective_target" == "$script_root/target" ]] || die \
    "refusing to clean $effective_target; this checkout owns $script_root/target
Unset CARGO_TARGET_DIR or remove the target-dir override before using this recipe.
Clean an intentional external target explicitly, from the process that owns it."
  ensure_local_target "$script_root"
  echo "→ cargo clean -p nessa-app -p nessa-server (dependencies kept)"
  (cd "$script_root" && cargo clean -p nessa-app -p nessa-server)
}

case "${1:-}" in
  create)      shift; cmd_create "$@" ;;
  isolate)     cmd_isolate ;;
  clean)       cmd_clean ;;
  remove)      shift; cmd_remove "$@" ;;
  list)        git -C "$repo_root" worktree list ;;
  path)        shift; cmd_path "$@" ;;
  check-hook-name) shift; check_hook_name "${1:-}" ;;
  claude-hook) cmd_claude_hook ;;
  claude-hook-remove) cmd_claude_hook_remove ;;
  *)           usage ;;
esac
