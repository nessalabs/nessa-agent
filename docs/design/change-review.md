# Change review: the `changes.*` methods and the agent's guide

Owner: [#1566](https://github.com/nessalabs/nessa-agent/issues/1566)
(tracking), contracts written by [#1567](https://github.com/nessalabs/nessa-agent/issues/1567).
Status: proposed. The wire types are in
[`protocol/product/v1.json`](../../protocol/product/v1.json) (`ChangesReadParams`
through `ChangesGuideSetResult`). No gateway serves these methods yet:
[#1568](https://github.com/nessalabs/nessa-agent/issues/1568) adds the
manifest entries together with their dispatch, because the socket tests refuse
a method nobody serves. The desktop's side of the same facts is in
[follow a change and its files](../state/services/desktop/workspace/change-versions.md),
[follow the guide](../state/services/desktop/workspace/change-guide-view.md) and
[reviewed marks](../state/services/desktop/workspace/change-review-marks.md);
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
Everything kept about a change is keyed by its repository: the guide by
`(gateway, root)`, and the desktop's reviewed marks as their page says. The `ready` answer carries `root`, so no reader
derives it, and `changes.guide.read` answers with `root` too.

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
A path appears at most once. When the tracked diff deletes a path that is
also untracked (after `git rm --cached`), the two are one `modified` row: the
old side from the base, the new side hashed from disk (or, over 1 MiB, given a
`largeStamp` like any large untracked file). An untracked nested
repository is listed by its folder's path without the trailing `/` git
prints. A path over 1,024 bytes is not listed and makes the listing
`truncated`, as more than 2,000 files or 500 untracked ones do.
The gateway counts their lines from the bytes it reads. A file over 1 MiB is
listed with `additions: 0`, `newBlob: null` and `largeStamp` set to
`size:mtime`, `changes.file` answers `tooLarge` for it, and that stamp goes
into the version instead of a hash.

`binary` in the listing is git's guess (a NUL byte, as `--numstat` reports it;
for an untracked file the gateway makes the same guess over the bytes it
read). Whether both sides are UTF-8 is known only when `changes.file` reads
them, so a file the listing calls text can still be answered `binary`.

A gitlink on either side (added, deleted, changed or moved; `git mv` of a
submodule is a rename with mode 160000) and an untracked folder that is a
repository are `submodule`. A moved submodule keeps its `oldPath`. Its
`oldBlob` is the base commit (null when new) and its `newBlob` the nested
`HEAD` (null when deleted). `changes.file` answers `binary` for a side that is
a commit (`git cat-file -t` says `commit`) or a folder on disk, so a submodule
never loops through `changed`.

The gateway computes the new side's blob id itself, as git would
(`"blob <len>\0" + bytes`, in the repository's object format): the file's
bytes, or the link text for a symlink. A submodule's new side is its nested
`HEAD` commit. `git hash-object` is not used, because it follows symlinks and
fails on a dangling one. Type changes and mode-only changes are `modified`.

## The version

The version is the SHA-256 of `baseCommit` and the sorted
`(path, oldPath, status, oldMode, newMode, oldBlob, newBlob)` rows, plus
`(size, mtime)` for files too large to hash. Two listings with the same
version list the same files with the same contents and modes, so a `chmod`
and a file turned into a symlink with the same text are different versions.
A version is a hash, so it never says which listing is newer: a reader orders
its own requests (see the desktop page).

Only the listing makes a version. One listing runs per root at a time. A
request joins a running listing only if that listing started after the request
arrived; otherwise it waits for the next one, which every later arrival shares.
So a guide check never uses a listing from before the agent's last edit.

## Every answer fits one frame

A request frame is at most 65,536 bytes, and the desktop closes the socket on
an ordinary answer larger than that. So no `changes.*` answer grows with the
change:

- **`changes.read` is paged.** Without `page`, git lists the change afresh
  (joining a listing as above) and the first page is answered. The gateway
  keeps the latest listing per root in memory; a request with
  `page: { version, offset }` is answered from it when its version is the
  one named, and `moved` otherwise (another listing replaced it, or the
  gateway restarted). A reader that gets `moved` reads again without `page`.
  A page ends before its JSON would pass 61,440 bytes, and holds at most 256
  rows and at least one unless the listing is empty. `next` names the
  following page's offset; `totals` and `truncated` are the whole listing's.
- **`changes.file` reads one side in ranges**, as `artifact.read` does:
  `side` is `old` or `new`, and each call answers at most `maxBytes` (32 KiB)
  from `offset` as base64, with the side's `size`. Every call reads the whole
  side and checks it (the old side by `oldBlob`, the new side by hashing to
  `newBlob`), so ranges joined by a reader are one blob's bytes. A deleted
  file has only an old side and an added file only a new one.
- **A guide is refused when it would not read back.** `guide_too_large`
  when the `changes.guide.read` answer that would carry it is over 61,440
  bytes of JSON. That bound also keeps a `changes.guide.set` request inside
  the frame. The agent's `set_change_guide` tool, which does not cross the
  socket, gets the same check.

Paths are at most 1,024 bytes and the repository fields are bounded, so
`scripts/check-product-protocol.mjs` checks from the schema's own bounds
that a `changes.file` answer and a `changes.read` page with one row always fit
in 61,440 bytes, every byte escaped at its worst.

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
    G-->>D: ready(version, root, files 0..k, next)
    D->>G: changes.read(conversationId, page(version, next))
    G-->>D: ready(files k+1.., no next)
    D->>G: changes.file(version, path, side new, offset 0)
    G->>G: read path once, hash it
    alt hash is newBlob
        G-->>D: ready(size, offset, data)
    else moved since the listing
        G-->>D: changed
        D->>G: changes.read(conversationId)
    end
    D->>G: changes.file(version, path, side old, offset 0)
    G->>Git: cat-file blob oldBlob
    alt blob there
        G-->>D: ready(size, offset, data)
    else not in this repository
        G-->>D: missing
    end
```

## Methods

| Method | Params | Result | Refusals |
|---|---|---|---|
| `changes.read` | `ChangesReadParams` | `ChangesReadResult` | `conversation_not_found`, `changes_git_unavailable`, `changes_git_failed` |
| `changes.file` | `ChangesFileParams` | `ChangesFileResult` | `conversation_not_found`, `changes_unavailable`, `changes_git_unavailable`, `changes_git_failed` |
| `changes.guide.read` | `ChangesGuideReadParams` | `ChangesGuideReadResult` | `conversation_not_found`, `changes_git_unavailable`, `changes_git_failed` |
| `changes.guide.set` | `ChangesGuideSetParams` | `ChangesGuideSetResult` | `conversation_not_found`, `changes_unavailable`, `changes_git_unavailable`, `changes_git_failed`, every `guide_*` code |

The codes are `ChangesErrorCode`. `changes.read` answers `moved`, `notRepository`,
`elsewhere` or `folderMissing` as states, not refusals. `changes.guide.read`
answers without `root` (and without a guide) in those cases. `changes.file`
and `changes.guide.set` refuse them as `changes_unavailable`: they name a
listing, and there is none. `changes.file` answers
`changed` only when the file on disk no longer hashes to `newBlob`: one call
costs one read and one hash, never a listing. When `oldBlob` is not in the
repository (a partial clone, or gc after the base moved) it answers
`missing`, which a reader shows and does not ask again for that version, so
a blob that will never come back cannot send it round `changed` and
`changes.read` for ever. A side that is not UTF-8, a commit or a folder is
`binary`; a side over 524,288 bytes is `tooLarge`.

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
   `truncated`, only listed files count. When `smaller.rest` is present it
   covers every listed file no part or group names, and this check passes:
   naming every path cannot fit the 61,440-byte read-back once a change
   passes about 800 files, so the agent names the files that matter and
   leaves the rest to `rest.label`, which the app lists in path order after
   the named groups;
4. 1 to 6 core parts, else `guide_parts_out_of_range` (this check owns the
   rule; the schema bounds `parts` only at 64 to cap the payload);
5. every `lines` range starts at or before its end and is inside its file
   (the old side for a deleted file), else `guide_bad_range`;
6. every sequence step names declared actors, else `guide_bad_sequence`;
7. its `changes.guide.read` answer at most 61,440 bytes as JSON, else
   `guide_too_large`.

The schema bounds each text field; the checks above are the gateway's.

## Storage

One guide per `root`, latest wins, kept durably with its version and the
conversation that wrote it. Erasing or deleting that conversation erases it,
and backups carry it.

## Shapes that are not unions

The product schema has no union types, so these shapes are flat with a rule
on which fields are present:

- `ChangesReadResult`: `version`, `root`, `repository`, `files`, `offset`,
  `totals` and `truncated` are present exactly when `state` is `ready`;
  `next` only then, and only when another page follows;
- `ChangesFileResult`: `size`, `offset` and `data` are present exactly when
  `state` is `ready`; `limit` exactly when `tooLarge`;
- `ChangeFlow`: either `before` and `after`, or `unchanged`;
- `ChangesGuideReadResult`: `root` is present when the folder is in a
  repository; `guide` and `version` are both present or both absent, and only
  with `root`. `ChangeGuide.smaller` is absent when there are no smaller
  changes;
- `ChangedFile`: `oldPath` is set for `renamed`, may be set for a moved
  `submodule`, and is null otherwise; `oldBlob` is null for `added` and set
  for `modified`, `deleted` and `renamed`; `newBlob` is null for `deleted`;
  a `submodule` has at least one of the two; and `largeStamp` is set only for
  an `added` or `modified` row whose untracked working-tree side has no
  `newBlob`.

`scripts/check-product-protocol.mjs` checks that the schema refuses each
contradictory combination.
