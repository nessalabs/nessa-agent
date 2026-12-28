# Change review: the `changes.*` methods and the agent's guide

Owner: [#1566](https://github.com/nessalabs/nessa-agent/issues/1566)
(tracking), contracts written by [#1567](https://github.com/nessalabs/nessa-agent/issues/1567).
Status: proposed. The wire types are in
[`protocol/product/v1.json`](../../protocol/product/v1.json) (`ChangesListParams`
through `ChangesSetGuideResult`). No gateway serves these methods yet:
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
derives it, and `changes.getGuide` answers with `root` too.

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

- git 2.44 or newer;
- `--no-lazy-fetch` as well as `GIT_NO_LAZY_FETCH=1` (git 2.44 and 2.45
  ignore the variable where some lazy fetches start), and
  `GIT_TERMINAL_PROMPT=0`, so a partial clone
  never fetches an absent object (which would write it into the repository,
  reach the network and perhaps wait on a credential prompt). A blobless
  clone whose base blobs are absent fails the listing's `git diff --numstat`,
  which answers `changes_git_failed` with git's message;
- `GIT_OPTIONAL_LOCKS=0`, so git never refreshes the index or races the
  agent's own git use for `index.lock`;
- `--attr-source=4b825dc642cb6eb9a060e54bf8d69288fbee4904` (the empty tree),
  so no `.gitattributes` applies, together with `-c core.attributesFile=`,
  `GIT_ATTR_NOSYSTEM=1`, and the `clean`, `smudge` and `process` commands of
  every filter driver configured for the root set empty, so no attribute
  source (the worktree, `info/attributes`, global or system) can run a
  filter: no clean filter, no LFS process, no line-ending change. A CRLF file whose base is LF shows as modified, and an
  LFS file shows as its working-tree bytes. Both match the raw bytes
  `changes.readFile` returns;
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
prints. A path over 1,024 bytes, a path that is not UTF-8, and a path that
holds a backslash are not listed and make the listing `truncated`, as more
than 2,000 files or 500 untracked ones do; none of them fails the listing.
The gateway counts their lines from the bytes it reads. A path that is gone,
or is not a regular file or a symlink, when the gateway reads it is left out
of the listing, as if it had gone before git listed it; it shows up in the
next listing if it comes back. The gateway opens files with `O_NOFOLLOW` and
`O_NONBLOCK`, so a FIFO cannot block a listing. A file it cannot read
(permissions) fails the listing with `changes_git_failed` and says which. A file over 1 MiB is
listed with `additions: 0`, `newBlob: null` and `largeStamp` set to
`size:mtime`, `changes.readFile` answers `tooLarge` for it, and that stamp goes
into the version instead of a hash.

`binary` in the listing is git's guess (a NUL byte, as `--numstat` reports it;
for an untracked file the gateway makes the same guess over the bytes it
read). Whether both sides are UTF-8 is known only when `changes.readFile` reads
them, so a file the listing calls text can still be answered `binary`.

A gitlink on either side (added, deleted, changed or moved; `git mv` of a
submodule is a rename with mode 160000) and an untracked folder that is a
repository are `submodule`. A moved submodule keeps its `oldPath`. Its
`oldBlob` is the base commit (null when new) and its `newBlob` the nested
`HEAD` (null when deleted, and null for a nested repository with no commit
yet, after `git init` there). A submodule has no text: the store never asks
`changes.readFile` for a `submodule` row, and the gateway answers `binary` from
the kept row if one does. It never looks the gitlink commit up, because a
submodule's commits live in `.git/modules`, not in the superproject. That
`binary` answer comes from the row with no identity check, the one
exception to the new-side rule below.

The gateway computes the new side's blob id itself, as git would
(`"blob <len>\0" + bytes`, in the repository's object format): the file's
bytes, or the link text for a symlink. A submodule's new side is its nested
`HEAD` commit. `git hash-object` is not used, because it follows symlinks and
fails on a dangling one. Type changes and mode-only changes are `modified`.

## The version

The version is the SHA-256 of `root`, the `repository` fields, `truncated`,
and the sorted `(path, oldPath, status, oldMode, newMode, oldBlob, newBlob)`
rows, plus `(size, mtime)` for files too large to hash. Two listings with the
same version are the same answer apart from paging: the same repository and
files with the same contents and modes, so a `chmod` and a file turned into
a symlink with the same text are different versions, and so is the same
change in another worktree.
A version is a hash, so it never says which listing is newer: a reader orders
its own requests (see the desktop page).

Only the listing makes a version. One listing runs per root at a time. A
request joins a running listing only if that listing started after the request
arrived; otherwise it waits for the next one, which every later arrival shares.
So a guide check never uses a listing from before the agent's last edit.

## The gateway keeps listings, and every read names one

The structural rule: a page or a file read is answered from a listing the
gateway keeps, never from what the request says. The gateway keeps, in memory and by version, the four listings per root used
most recently, at most 16 listings across all roots, and none unused for 10
minutes; a listing is used when it is made and each time it serves a page or
a file. A listing holds at most 2,000 rows of at most about 2.2 KB each, so
the cache stays under about 70 MB at its worst and is usually a few hundred
KB. A listing made for anyone (another device, the agent's
`read_changes`, a guide check) is kept the same way, so a reader in the
middle of its pages keeps its listing unless four newer listings for its
root, or sixteen across all roots, are made first, or it stops reading for
ten minutes. Each of those ends in `moved`, never in a wrong answer.

Every page or file read resolves `conversation_folder` and its `root` first,
as `changes.list` does. A kept listing serves the request only when its
`root` is that root; otherwise the answer is `moved`. So a version learned
from another repository reads nothing, and a conversation whose folder has
moved is never served from its old repository.

- A request that names a version no kept listing has is answered `moved`
  (the listing has gone, or the gateway restarted): read again.
- `changes.readFile`'s `(path, oldBlob, newBlob)` must be a row of that listing,
  else `invalid_request`. The gateway takes the row's status and sides from
  what it kept, so a path outside the repository, a `..` segment or a side
  the row does not have is refused before anything is opened. Paths cannot
  hold an empty, `.` or `..` segment, and the new side is opened without
  following a symlink in a folder on the way.
- A page offset at or past the listing's last row, or a file offset at or
  past the side's size (other than 0 for an empty side), is
  `invalid_request`. For the new side the identity check comes first, so a
  file cut shorter since the listing answers `changed`, not
  `invalid_request`.

## Every answer fits one frame

A request frame is at most 65,536 bytes, and the desktop closes the socket on
an ordinary answer larger than that. So no `changes.*` answer grows with the
change:

- **`changes.list` is paged.** Without `page`, git lists the change afresh
  (joining a listing as above), the gateway keeps it, and the first page is
  answered. A request with `page: { version, offset }` is answered from the
  kept listing with that version, or `moved`. A reader that gets `moved`
  reads again without `page`; the desktop does that at most twice in a row
  and then shows an error with Retry, so steady edits cannot keep it
  loading.
  A page ends before its JSON would pass 61,440 bytes, and holds at most 256
  rows and at least one unless the listing is empty. `next` names the
  following page's offset; `totals` and `truncated` are the whole listing's.
- **`changes.readFile` reads one side in ranges**, as `artifacts.read` does:
  `side` is `old` or `new`, and each call answers at most `maxBytes` (32 KiB)
  from `offset` as base64, with the side's `size`. Every call reads the whole
  side and checks it (the old side by `oldBlob`, the new side by hashing to
  `newBlob`), so ranges joined by a reader are one blob's bytes. A deleted
  file has only an old side and an added file only a new one. The new side's
  identity comes first: the gateway hashes what is on disk (streaming, for a
  file of any size) or, for a file listed with `largeStamp`, compares its
  `size:mtime`. If that is not the row's, the answer is `changed` and
  nothing else. Only a side that matches is answered `ready`, `binary` or
  `tooLarge`, so a file edited into binary bytes or past the limit reads as
  changed, not as a verdict about the listing's version.
- **A guide is refused when it would not read back.** `guide_too_large`
  when the `changes.getGuide` answer that would carry it is over 61,440
  bytes of JSON. That bound also keeps a `changes.setGuide` request inside
  the frame. The agent's `set_change_guide` tool, which does not cross the
  socket, gets the same check.

Paths are at most 1,024 bytes and the repository fields are bounded, so
`scripts/check-product-protocol.mjs` checks from the schema's own bounds
that a `changes.readFile` answer and a `changes.list` page with one row always fit
in 61,440 bytes, every byte escaped at its worst.

```mermaid
sequenceDiagram
    participant D as Desktop
    participant G as Gateway
    participant F as conversation_folder
    participant Git as git (read only)
    D->>G: changes.list(sessionId)
    G->>G: admit (owner, projects.read)
    G->>F: folder of conversation
    F-->>G: Folder(path)
    G->>Git: rev-parse --show-toplevel, find base
    G->>Git: diff --raw --numstat -M base, ls-files -o
    G->>G: hash new sides, version = sha256(rows)
    G->>G: keep the listing by version
    G-->>D: ready(version, root, files 0..k, next)
    D->>G: changes.list(sessionId, page(version, next))
    G-->>D: ready(files k+1.., no next)
    D->>G: changes.readFile(version, path, side new, offset 0)
    G->>G: row of the kept listing? else invalid_request or moved
    G->>G: read path once, hash it
    alt hash is newBlob
        G-->>D: ready(size, offset, data)
    else moved since the listing
        G-->>D: changed
        D->>G: changes.list(sessionId)
    end
    D->>G: changes.readFile(version, path, side old, offset 0)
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
| `changes.list` | `ChangesListParams` | `ChangesListResult` | `invalid_request`, `session_not_found`, `changes_git_unavailable`, `changes_git_failed` |
| `changes.readFile` | `ChangesReadFileParams` | `ChangesReadFileResult` | `invalid_request`, `session_not_found`, `not_a_repository`, `changes_git_unavailable`, `changes_git_failed` |
| `changes.getGuide` | `ChangesGetGuideParams` | `ChangesGetGuideResult` | `invalid_request`, `session_not_found`, `changes_git_unavailable`, `changes_git_failed` |
| `changes.setGuide` | `ChangesSetGuideParams` | `ChangesSetGuideResult` | `invalid_request`, `session_not_found`, `not_a_repository`, `changes_git_unavailable`, `changes_git_failed`, every `guide_*` code |

The codes are `ChangesErrorCode`. `changes.list` answers `moved`, `notRepository`,
`elsewhere` or `folderMissing` as states, not refusals. `changes.getGuide`
answers without `root` (and without a guide) in those cases. `changes.readFile`
and `changes.setGuide` refuse them as `not_a_repository`: they name a
listing, and there is none. `changes.readFile` answers
`changed` only when the file on disk is no longer the row's new side: one call
costs one read and one hash, never a listing. When `oldBlob` is no longer in
the repository (gc after the base moved; lazy fetch is off) it answers
`missing`, which a reader shows and does not ask again for that version, so
a blob that will never come back cannot send it round `changed` and
`changes.list` for ever. A side that is not UTF-8, and a submodule row, are
`binary`; a side over 524,288 bytes is `tooLarge`. `moved` means the listing
is no longer kept. `invalid_request` covers the cases in the section above.

### Who may call

`changes.*` reads the owner's disk, untracked files included, so only the
owner's own devices may call:

- manifest grant `projects.read`, which paired readers do not hold;
- a new owner rule in the conversation access Cedar policy, new
  `AccessAction` variants, and no `readers.cedar` rule;
- the owner's phone calls them as its owner;
- a new admission lane `changeReads`, with its limit row;
- all four on the owner's CLI and MCP surface (`changes.list`,
  `changes.readFile` and `changes.getGuide` are read only), with no
  subscription.

The handler shape follows `artifacts.read`: admit one conversation, then work.

## The agent's tools

The agent in a chat does not see the owner's `nessa mcp` surface. Two
conversation tools are bound to the chat the turn runs in and admitted as the
`AgentTurn` principal by a new Cedar action, as `conversation.ask_owner` is:

- `read_changes { page? }`: the listing for its own folder, paged like
  `changes.list` but sized for a tool result: at most 100 rows and 16 KiB of
  text per result, as the other conversation tools are, and at least one row
  unless the listing is empty (one row may take a result past 16 KiB), so
  `next` always moves on. Each result carries
  `version`, `root`, `repository` (name, branch, baseRef, baseCommit, so the
  agent never works out the base itself), `truncated`, `totals`, `offset`,
  `next` and the rows' `path`, `oldPath`, `status`, `additions`, `deletions`
  and `binary`, without blobs. Without `page` it lists afresh; with
  `page: { version, offset }` it reads the kept listing, or says `moved`. It
  is a listing like any other: it is kept, and it can be the one a guide is
  written for;
- `set_change_guide { version, guide }`: the same checks as
  `changes.setGuide`.

## Guide checks

One function checks a guide for both writers, in this order, and answers the
first that fails:

1. `version` equals a fresh listing's version, else `revision_moved` (the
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
5. every `lines` range starts at or before its end, is inside its file (the
   old side for a deleted file), and points into a side of at most 524,288
   bytes, the same limit as `changes.readFile` (one constant), so the app can
   read every range a guide names, else `guide_bad_range`;
6. every sequence step names declared actors, else `guide_bad_sequence`;
7. its `changes.getGuide` answer at most 61,440 bytes as JSON, else
   `guide_too_large`.

The schema bounds each text field; the checks above are the gateway's.

## Storage

One guide per `root`, latest wins, kept durably with its version and the
conversation that wrote it. Erasing or deleting that conversation erases it,
and backups carry it.

## Shapes that are not unions

The product schema has no union types, so these shapes are flat with a rule
on which fields are present:

- `ChangesListResult`: `version`, `root`, `repository`, `files`, `offset`,
  `totals` and `truncated` are present exactly when `state` is `ready`;
  `next` only then, and only when another page follows;
- `ChangesReadFileResult`: `size`, `offset` and `data` are present exactly when
  `state` is `ready`; `limit` exactly when `tooLarge`;
- `ChangeFlow`: either `before` and `after`, or `unchanged`;
- `ChangesGetGuideResult`: `root` is present when the folder is in a
  repository; `guide` and `version` are both present or both absent, and only
  with `root`. `ChangeGuide.smaller` is absent when there are no smaller
  changes;
- `ChangedFile`: `oldPath` is set for `renamed`, may be set for a moved
  `submodule`, and is null otherwise; `oldBlob` is null for `added` and set
  for `modified`, `deleted` and `renamed`; `newBlob` is null for `deleted`;
  a `submodule` may have either or both null (both for a nested repository
  with no commit yet); and `largeStamp` is set only for
  an `added` or `modified` row whose untracked working-tree side has no
  `newBlob`.

`scripts/check-product-protocol.mjs` checks that the schema refuses each
contradictory combination.
