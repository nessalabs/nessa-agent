# Feature: Worktrees that share disk space

## User intent

Saurav, 2026-12-30, asked whether Nessa can make worktrees that take almost no disk space,
the way git-twig does, and then: "Yeah we can have support that and include that in settings
what default users want".

A worktree is a second folder of the same repository, so nearly all its files are already on
the disk. APFS on a Mac, and Btrfs and XFS on Linux, can keep such a file once until one of the
two folders changes it. Nessa uses that for the worktrees it makes for chats, unless a person
turns it off.

## Requirements

- **SHAREDISK-001**: A new worktree shares each file that Git lists as the same in the project's folder, when the disk can. A change on either side stays on that side.
  Model rules: gateway-shared-files#ProjectIsLeftAlone
  Required scenarios: only-the-same-files-are-shared, a-change-stays-on-its-side
- **SHAREDISK-002**: A worktree that shares holds exactly what one written by Git holds, whatever the project's folder really has in it: a file someone is editing, one that may be run or not, a link, a folder or nothing where a file should be. A file that Git changes as it writes it, such as its line endings or through a filter like Git LFS, is written by Git. On a Mac a shared file also keeps the marks macOS put on the one in the project's folder.
  Model rules: gateway-shared-files#HoldsTheBranch
  Required scenarios: whatever-the-folder-holds, files-git-changes-on-the-way, a-repository-that-asks-for-other-line-ends, a-repository-that-ignores-what-may-run, another-branch-than-the-folder-is-on
- **SHAREDISK-003**: When the disk can not share, Git writes the files. One file that can not be shared does not keep the others from it. The chat is not told, because nothing it does depends on it.
  Model rules: gateway-shared-files#EndsOnlyWhenLate, gateway-shared-files#AlwaysGoesOn
  Required scenarios: a-disk-that-can-not-share, a-disk-that-stops-sharing, one-file-that-can-not-be-shared
- **SHAREDISK-004**: Sharing counts toward the time a worktree may take. When that runs out, the worktree is cleared only after the last file has landed, so nothing of it comes back.
  Model rules: gateway-shared-files#NothingComesBack
  Required scenarios: nothing-comes-back
- **SHAREDISK-005**: Sharing is on until someone who manages the gateway's machines turns it off. The choice is the gateway's, is kept when it starts again, and holds for the worktrees made after it. Each change is written down with who made it before it is made, and one that can't be written down is not made. While the choice can't be read, Git writes the files.
  Model rules: gateway-shared-files#SharesOnlyWhenAsked
  Required scenarios: on-until-turned-off, each-change-is-written-down, a-choice-that-can-not-be-read, the-choice-over-the-gateway
- **SHAREDISK-006**: Settings, Chat has the choice as a switch for each environment, in Advanced mode only.
  Required scenarios: the-switch, the-switch-in-the-window

## Plan

`GitWorktrees` makes the worktree without files, clones what the project's folder has in
common with it and Git does not change on the way, lets Git hash each cloned file as it is, and
lets Git write what is missing or different. So Git, and not Nessa, decides that the worktree is right. `GatewayChoice` owns
the choice. Copying a chat's own unfinished work, and threads that come home from another machine,
still write every file.

The states are in [A worktree that shares disk space](../../../docs/state/services/gateway/shared-files.md).

## Measured

nessa-agent, 15,196 files, on 2026-12-30: a worktree takes 223 MB without sharing, 12 MB with
it on XFS and 32 MB on Btrfs. Making it took 3.1 seconds instead of 1.3 on XFS, because Git
reads each shared file twice: once to compare it and once for its index. The Mac part compiles
and has never run.
