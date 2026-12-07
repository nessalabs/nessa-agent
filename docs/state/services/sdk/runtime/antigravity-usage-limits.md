---
id: sdk-runtime-antigravity-usage-limits
title: "An Antigravity usage limit: one read of agy's usage decides when the
  turn can continue"
kind: statechart
status: proposed
parent: sdk-runtime
summary: "agy reports a limit only as the text of a failed session/prompt. After
  a failed turn the SDK reads `agy usage --output-format json` once. The Gemini
  windows at zero in that answer are what stopped the turn: the latest of their
  resets is when it can continue, a reset Google does not report keeps the limit
  Unknown, and no window at zero leaves it a plain failure unless agy's own
  limit text said otherwise. The limit row also names the account's plan and
  offers its upgrade link, both from the session's _meta.antigravity.tier."
sources:
  - docs/state/tla/services/sdk/AntigravityLimit.tla
  - design/features/agents/antigravity.md
  - docs/design/usage-limit-continuation.md
  - crates/nessa-sdk/src/infrastructure/acp/vendors/antigravity/mod.rs
  - verification/agents/recordings/antigravity-1.5.25.json
diagramLinks: {}
model:
  spec: tla/services/sdk/AntigravityLimit.tla
  config: tla/services/sdk/AntigravityLimit.cfg
  steps:
    Spend: "Work elsewhere on the same account uses a window up."
    Tick: "The clock moves and Google refreshes every window whose reset arrived."
    Run: "A turn runs, or a due continuation is delivered; a Gemini window at zero
      fails it with agy's limit text and the SDK starts the one usage read."
    Answer: "The usage read answers with Google's windows as they are now, and the
      turn's limit is decided from the Gemini windows at zero."
    ReadFails: "The usage read fails or times out, and the limit stays Unknown."
    TimerRead: "A reader on a timer, which the rules forbid."
    Deliver: "The scheduled continuation is delivered once its instant passed."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-07T12:37:52.406Z
  config: tla/services/sdk/AntigravityLimit.cfg
  modelDigest: 10e9f42044ea4afd8e0a077a5d134e7b7a7e4bcfc013f91b84981bce45dc5b07
  states: 1469
  held:
    - TypeOK
    - NoContinueIntoExhaustion
    - UnknownStaysUnknownRule
    - KnownIsTimed
    - ReadsBounded
    - Witness
    - ExhaustionEnds
  broke: []
  unchecked: []
---
# An Antigravity usage limit

Antigravity (`agy acp`, 1.5.25) gives Nessa no structured limit. Reading the
binary shows a failed turn answers `session/prompt` with a JSON-RPC error whose
message is the upstream text ("You have exhausted your quota on this model.",
"5-hour usage limit reached", "5-hour third-party usage limit reached"), most
likely code `-32603`, with no `data` naming a window or a reset. `usage_update`
carries only the context window. The windows live at Google and reach the
machine only through `agy usage --output-format json` (one network round trip,
about 2 s, no TTY), which answers the groups and their buckets:

| Bucket | Window | Group |
| --- | --- | --- |
| `gemini-5h` | `5h` | Gemini models (every model Nessa binds for Antigravity) |
| `gemini-weekly` | `weekly` | Gemini models |
| `3p-5h`, `3p-weekly` | `5h`, `weekly` | Claude and GPT models inside agy, which Nessa does not bind |

Each bucket has `remaining_fraction` and an RFC 3339 `reset_time`;
`1970-01-01T00:00:00Z` means Google does not report one.

```mermaid
stateDiagram-v2
    [*] --> Running: send or delivered continuation
    Running --> Done: the turn ends normally
    Running --> Reading: session/prompt failed (not sign-in, not cancel)
    Reading --> Limited: a Gemini window is at zero
    Reading --> Limited: no window at zero, but agy's own limit text (Unknown)
    Reading --> Failed: no window at zero and no limit text
    Reading --> Limited: the read failed or timed out, and agy's limit text (Unknown)
    Reading --> Failed: the read failed or timed out, and no limit text
    Limited --> Running: a timed limit's instant passed and the continuation is delivered
    Limited --> [*]: Unknown, or the person sends again
    Failed --> [*]
    Done --> [*]
```

## Who decides

| Owner | Decides |
| --- | --- |
| Antigravity's error reader (`vendors/antigravity`) | Whether a failed prompt is a limit candidate, and the limit from the one usage read |
| The usage read (the Antigravity process adapter) | Nothing: it runs `agy usage --output-format json` under the chat's own `HOME`, with a 10 s bound, and hands back the parsed buckets |
| `UsageLimit` | The one place the reset instant lives, read by the scheduled continuation as for Claude and Codex |
| Scheduled-message store | When the continuation is delivered ([usage-limit-continuation.md](usage-limit-continuation.md)) |

## Rules

- **The read happens only after a failed turn.** Each read refreshes the quota
  summary at Google, so Nessa never reads on a timer or at start. One failed
  turn makes at most one read, and its answer belongs to that turn alone, so no
  answer can land on a later turn.
- **Only the Gemini group counts.** Nessa binds only Gemini models in
  Antigravity, so the `3p-*` buckets never stop a Nessa turn, and their 1970
  resets never make a Gemini limit Unknown.
- **A window at zero is the evidence.** `remaining_fraction` of exactly 0 in a
  Gemini bucket makes the failure a usage limit even when the error text is
  new to Nessa. Without one, only agy's own limit texts from the pinned version
  (above) make it one, and then it is Unknown: the window may already have
  refreshed between the error and the read.
- **The latest reset wins.** When both Gemini windows are at zero, the turn can
  continue only after both refreshed, so the limit's instant is the later of
  the two resets.
- **Unknown stays Unknown.** When any Gemini window at zero has no reported
  reset, the limit is Unknown and nothing is scheduled; a known reset on the
  other window does not stand in for it.
- **The instant is checked as for every agent.** It is kept only inside
  2024-01-01 through 2100-01-01 UTC, and the scheduler requires it to be after
  the gateway clock.
- **The plan rides with the limit.** `session/new` answers
  `_meta.antigravity.tier` (`name`, `upgradeUri`). The profile keeps it for the
  session, and a limit from that session carries the plan name and, when it is
  an `https` URL, the upgrade link. The limit row shows them; nothing else does.

## Model

`AntigravityLimit.tla` follows two turns on one account through three
windows (two Gemini, one other group's) over a short clock. Google refreshes a
window when its reset arrives; work elsewhere can spend one at any time.

| Rule | Meaning |
| --- | --- |
| `NoContinueIntoExhaustion` | A delivered continuation comes after every window its read found at zero was refreshed |
| `UnknownStaysUnknownRule` | A timed limit has no window at zero without a reported reset |
| `KnownIsTimed` | When every Gemini window at zero reports its reset, the limit is timed |
| `ReadsBounded` | There are never more usage reads than failed turns |
| `ExhaustionEnds` | A timed limit inside the horizon is continued |

Negative controls (`scripts/state-docs/probes/antigravity-limit.mjs`): taking
the earlier reset, reading 1970 as an instant, counting the other group, and a
reader on a timer each break the rule named above, and a witness shows a
continuation is delivered.
