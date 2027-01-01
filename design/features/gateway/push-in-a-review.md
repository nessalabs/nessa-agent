# Feature: What a waiting git push would send

## User intent

Saurav, 2026-12-28, on the iPhone app: "i want full support for nessa app". When an
agent asks to run `git push`, the phone shows the commits that would leave the
computer, not only the command.

The primitive is a fact about a review: what allowing it would do, read by the
gateway. It is part of what `reviews.read` answers, for every client.

## Requirements

- **PUSHREVIEW-001**: Only one plain `git push` is read: known flags, at most a remote and one branch. A command with anything else in it is left alone.
  Required scenarios: a-plain-push-is-read, any-other-command-is-left-alone
- **PUSHREVIEW-002**: The commits are those the branch does not have on the remote, as this computer last saw it, newest first. A branch the remote is not known to have gets those no branch of the remote has. The remote is never asked.
  Required scenarios: a-known-branch-gets-what-it-lacks, a-new-branch-gets-what-the-remote-lacks, a-replaced-commit-is-told-as-it-is-sent
- **PUSHREVIEW-003**: At most 20 commits are told, each title cut to 200 characters, with the number left out. Characters that hide or reorder text are shown as “�”.
  Required scenarios: twenty-commits-and-the-number-left-out, a-title-hides-nothing
- **PUSHREVIEW-004**: Nothing is told when Git would refuse the push, when it would take commits away from the remote, or when Git's settings could send more than the named branch or send it elsewhere, or to more than one address. Nor when the remote's branches are kept here under other names, when a name in the command is not a branch's or could be a tag's, or when the computer saw the remote anew while it was read.
  Required scenarios: what-git-would-refuse-or-change-is-not-told, settings-that-send-more-or-elsewhere, the-computers-own-settings-count, a-remote-kept-under-other-names, a-destination-that-may-be-a-tag, names-git-would-refuse, a-remote-seen-anew-while-reading, a-push-that-takes-commits-away, a-folder-that-is-no-repository-tells-nothing
- **PUSHREVIEW-005**: `reviews.read` carries it as `push` on the agent's own review of a command, under every name `CallKind` knows a shell by, and on no other. A command that names no folder is read in the chat's. A folder it names is read only when it really is inside the chat's, links followed; otherwise nothing is told.
  Required scenarios: the-review-says-what-a-push-would-send, the-commands-own-folder-is-read, a-link-out-of-the-chats-folder-tells-nothing, any-other-review-has-no-push, a-waiting-push-says-its-commits
- **PUSHREVIEW-006**: A push is told only when the whole review with it fits in the one part that was asked for. A review read in several parts tells none, so its parts always belong to one another. Every read from the start reads the repository again.
  Required scenarios: a-review-in-parts-tells-no-push
- **PUSHREVIEW-007**: A push that can not be read, in three seconds counted from asking whether the person may, or because reading changes is refused or not recorded, never keeps the review from being read. A record once begun is finished, also after those seconds. A chat reads one push at a time.
  Required scenarios: the-review-is-read-when-the-push-is-not, a-slow-repository-is-read-once-at-a-time, a-stuck-record-does-not-hold-the-review, a-review-that-ended-meanwhile-is-not-shown

## Plan

`nessa-changes` owns what is read of a repository, so it owns this too.
`PushCommand` reads the words of a command and does no I/O. The Git reader finds the
branch and its commits. The chats' service takes the words from the review with the
reader the machines' tools already use, asks the policy for `changes.read`, and adds
the answer to the review.

## Verification

The scenarios are `spec_pushreview_*` tests: in `nessa-changes` for the words, in
`nessa-changes-git` with real repositories, and in `nessa-conversation` for the
review. The evaluation story `review-says-what-a-push-sends` asks for a push in a chat
with a repository that has a remote.
