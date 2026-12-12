# 2177. Native hooks are on until someone turns them off, and shared turns honour them

## Purpose

People run Claude and Codex with their own hooks and settings; Nessa should
not quietly switch those off. This record changes two parts of
[768](768-native-harness-hooks.md): the default, and what Drive and shared-use
turns do while hooks are on. The per-harness switch, its storage and its audit
stay as 768 decided.

- **Date:** 2026-12-12
- **Status:** accepted

## Context

768 made the choice off by default, so Claude loaded no settings source and
both harnesses were asked to suppress their hooks. Drive and shared-use
admission refused a turn whenever hooks were on, because a hook can approve a
tool call before Nessa's per-call check sees it. With hooks on by default,
that refusal would have turned Drive and sharing off for everyone who did not
first find the switch.

## Decision

A gateway with no saved choice (`native-hooks.json` missing) starts Claude and
Codex with their own hooks; Claude loads its `user`, `project` and `local`
settings sources and is not sent `disableAllHooks`. A damaged choice file, or
a pending change whose marker cannot be read, still loads as off. Drive grant
turns and shared-use turns are admitted and sent with hooks on: the policy
still checks every call the agent asks about, and the share dialog says the
agent's own hooks still run. HOSTRT-028 is the rule.

## Alternatives considered

- Hooks on, Drive and shared-use turns refused while they are on: kept 768's
  guarantee, but made Drive and sharing fail by default. Rejected by the owner.
- Hooks on, but off for chats that run on a grant or a share: kept both, at
  the cost of a launch that knows it serves a grant. Rejected: users are in
  control of their hooks, and Nessa should not second-guess them.
- Load only the hooks from the settings files, not their permission rules:
  needs measuring on the CLI and still changes what the person configured.

## Consequences

A gateway that never saved a choice turns hooks on when it updates, and so
does one whose only command left the switch where it was (that command
records its outcome but writes no file). Deleting `native-hooks.json` puts
the default back. A fresh install behaves like the CLI the person already runs, including their
own allow rules, which can let a tool run in Ask without a Nessa prompt. A
grant's or share's tool policy no longer covers a call a hook answers first;
the person sharing is told. Turning hooks off restores 768's suppression and
the checked-only path for every call. Watch for: someone surprised that a
shared chat ran a tool their policy denies, which would argue for the
per-chat switch above.
