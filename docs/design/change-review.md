# Change review: the `changes.*` methods and the agent's guide

Owner: [#1566](https://github.com/nessalabs/nessa-agent/issues/1566)
(tracking), contracts written by [#1567](https://github.com/nessalabs/nessa-agent/issues/1567).
Status: proposed. The wire types are in
[`protocol/product/v1.json`](../../protocol/product/v1.json) (`ChangesReadParams`
through `ChangesGuideSetResult`). No gateway serves these methods yet:
[#1568](https://github.com/nessalabs/nessa-agent/issues/1568) adds the
manifest entries together with their dispatch, because the socket tests refuse
a method nobody serves. The desktop's side of the same facts is in
[follow a change and its guide](../state/services/desktop/workspace/change-versions.md);
the card and the focus view are in
[open the chat details card and a focus view](../state/services/desktop/workspace/chat-details-card-and-focus-view.md).

## What a change is

A change belongs to a folder, not to a chat: chats in one channel share their
folder. One function, `conversation_folder(id) -> Folder | Elsewhere | Missing`,
decides a conversation's folder, and it admits nothing: each caller admits
first. `terminal_place`, the chat card's Environment row and every `changes.*`
call use it.

The change is the whole git repository that holds the folder. `root` is
`git rev-parse --show-toplevel` run there, and every path is relative to it.
Everything kept about a change (its guide, the desktop's reviewed marks) is
keyed by `(gateway, root)`. The `ready` answer carries `root`, so no reader
derives it.

The working tree is compared with the merge base of `HEAD` and the first of
`refs/remotes/origin/HEAD`, `origin/main`, `origin/master`, `main`, `master`
that exists. The branch's own upstream is never the base, because that would
hide commits already pushed. A detached `HEAD` works the same. An unborn
`HEAD`, or no base found, compares with the empty tree. The change holds the
branch's commits, staged and unstaged edits, and untracked files that
`.gitignore` does not ignore.

## Nessa writes nothing into the repository

There is no snapshot, no temporary index, no object store and no copy of
files. Every git call runs with:

- git 2.40 or newer;
- `GIT_OPTIONAL_LOCKS=0`, so git never refreshes the index or races the
  agent's own git use for `index.lock`;
- `--attr-source=4b825dc642cb6eb9a060e54bf8d69288fbee4904` (the empty tree),
  so no `.gitattributes` applies: no clean filter, no LFS process, no
  line-ending change. A CRLF file whose base is LF shows as modified, and an
  LFS file shows as its working-tree bytes. Both match the raw bytes
  `changes.file` returns;
- `-c core.fsmonitor=false -c diff.external= --no-ext-diff --no-textconv`, so
  user configuration cannot run a program.

Tracked files come from one call,
`git diff --raw --numstat -z -M --find-renames=50% -l 1000 <base>`, so the
statuses and the line counts cannot disagree. Renames are found for tracked
files only: an unstaged move is a delete and an untracked add.

Untracked files come from `git ls-files -o --exclude-standard -z`, at most 500.
The gateway counts their lines from the bytes it reads. A file over 1 MiB is
listed with `additions: 0` and `newBlob: null`, `changes.file` answers
`tooLarge` for it, and its `(size, mtime)` goes into the version instead of a
hash. An untracked folder that is a repository is a `submodule`.

The gateway computes the new side's blob id itself, as git would
(`"blob <len>\0" + bytes`, in the repository's object format): the file's
bytes, or the link text for a symlink. A submodule's new side is its nested
`HEAD` commit. `git hash-object` is not used, because it follows symlinks and
fails on a dangling one. Type changes and mode-only changes are `modified`.

## The version

The version is the SHA-256 of `baseCommit` and the sorted
`(path, status, oldBlob, newBlob)` rows, plus `(size, mtime)` for files too
large to hash. Two listings with the same version list the same files with the
same contents. A version is a hash, so it never says which listing is newer:
a reader orders its own requests (see the desktop page).

Only the listing makes a version. One listing runs per root at a time. A
request joins a running listing only if that listing started after the request
arrived; otherwise it waits for the next one, which every later arrival shares.
So a guide check never uses a listing from before the agent's last edit.

```mermaid
sequenceDiagram
    participant D as Desktop
    participant G as Gateway
    participant F as conversation_folder
    participant Git as git (read only)
    D->>G: changes.read(conversationId)
    G->>G: admit (owner, conversation.write)
    G->>F: folder of conversation
    F-->>G: Folder(path)
    G->>Git: rev-parse --show-toplevel, find base
    G->>Git: diff --raw --numstat -M base, ls-files -o
    G->>G: hash new sides, version = sha256(rows)
    G-->>D: ready(version, root, repository, files, totals, truncated)
    D->>G: changes.file(version, path, oldBlob, newBlob)
    G->>Git: cat-file blob oldBlob
    G->>G: read path once, hash it
    alt hash is newBlob and oldBlob exists
        G-->>D: ready(oldText, newText)
    else moved since the listing
        G-->>D: changed
        D->>G: changes.read(conversationId)
    end
```

## Methods

| Method | Params | Result | Refusals |
|---|---|---|---|
| `changes.read` | `ChangesReadParams` | `ChangesReadResult` | `conversation_not_found`, `changes_git_unavailable`, `changes_git_failed` |
| `changes.file` | `ChangesFileParams` | `ChangesFileResult` | `conversation_not_found`, `changes_git_unavailable`, `changes_git_failed` |
| `changes.guide.read` | `ChangesGuideReadParams` | `ChangesGuideReadResult` | `conversation_not_found` |
| `changes.guide.set` | `ChangesGuideSetParams` | `ChangesGuideSetResult` | `conversation_not_found` and every `guide_*` code |

The codes are `ChangesErrorCode`. `changes.read` answers `notRepository`,
`elsewhere` or `folderMissing` as states, not refusals. `changes.file` answers
`changed` when the file on disk no longer hashes to `newBlob`, or `oldBlob` is
gone from the repository (gc after a rebase): one file costs one read and one
hash, never a listing. Text that is not UTF-8 is `binary`; a side over
524,288 bytes is `tooLarge`.

### Who may call

`changes.*` reads the owner's disk, untracked files included, so only the
owner's own devices may call:

- manifest grant `conversation.write`, which paired readers do not hold;
- a new owner rule in the conversation access Cedar policy, new
  `AccessAction` variants, and no `readers.cedar` rule;
- not in the owner-phone allowlist;
- a new admission lane `changeReads`, with its limit row;
- all four on the owner's CLI and MCP surface (`changes.read`,
  `changes.file` and `changes.guide.read` are read only), with no
  subscription.

The handler shape follows `artifact.read`: admit one conversation, then work.

## The agent's tools

The agent in a chat does not see the owner's `nessa mcp` surface. Two
conversation tools are bound to the chat the turn runs in and admitted as the
`AgentTurn` principal by a new Cedar action, as `conversation.ask_owner` is:

- `read_changes`: the `changes.read` answer for its own folder;
- `set_change_guide { version, guide }`: the same checks as
  `changes.guide.set`.

## Guide checks

One function checks a guide for both writers:

1. `version` equals a fresh listing's version, else `guide_stale` (the
   message names the current version);
2. every `path` is a file of that version, else `guide_unknown_path`;
3. every listed file is in at least one part or group, else
   `guide_incomplete` (at most 20 missing paths named); when the listing is
   `truncated`, only listed files count;
4. 1 to 6 core parts, else `guide_parts_out_of_range`;
5. every `lines` range is inside its file (the old side for a deleted file),
   else `guide_bad_range`;
6. every sequence step names declared actors, else `guide_bad_sequence`;
7. at most 256 KiB as JSON, else `guide_too_large`.

The schema bounds each text field; the checks above are the gateway's.

## Storage

One guide per `root`, latest wins, kept durably with its version and the
conversation that wrote it. Erasing or deleting that conversation erases it,
and backups carry it.

## Shapes that are not unions

The product schema has no union types, so three shapes are flat with a rule
on which fields are present:

- `ChangesReadResult`: `version`, `root`, `repository`, `files`, `totals` and
  `truncated` are present exactly when `state` is `ready`;
- `ChangesFileResult`: `oldText` and `newText` are always present and are
  null unless `state` is `ready`; `limit` is present exactly when `tooLarge`;
- `ChangeFlow`: either `before` and `after`, or `unchanged`;
- `ChangesGuideReadResult`: `guide` and `version` are both present or both
  absent; `ChangeGuide.smaller` is absent when there are no smaller changes.

`scripts/check-product-protocol.mjs` checks that the schema refuses each
contradictory combination.
