---
id: sdk-runtime-antigravity-usage-limits
title: "An Antigravity usage limit: one read of agy's usage decides when the
  turn can continue"
kind: statechart
status: proposed
parent: sdk-runtime
summary: "agy reports a limit only as the text of a failed session/prompt. The
  pure reader decides from agy's own pinned limit texts whether a failure is a
  limit; only then the worker reads `agy usage --output-format json` once,
  shared by the account's waiting turns. The Gemini windows at zero set the
  reset to the latest of theirs; an unreported reset, a reset not after the
  gateway clock, no window at zero or a failed read leave it Unknown. agy
  already ended the turn, so a Stop during the read is answered once the bounded
  read settles and the limit stands. The limit row also shows the account's plan
  and upgrade link from _meta.antigravity.tier."
sources:
  - docs/state/tla/services/sdk/AntigravityLimit.tla
  - design/features/agents/antigravity.md
  - docs/design/usage-limit-continuation.md
  - crates/nessa-sdk/src/infrastructure/acp/vendors/antigravity/mod.rs
  - crates/nessa-sdk/src/infrastructure/acp/executions/worker.rs
  - crates/nessa-sdk/src/application/agent_execution/agents/usage_limit.rs
diagramLinks: {}
model:
  spec: tla/services/sdk/AntigravityLimit.tla
  config: tla/services/sdk/AntigravityLimit.cfg
  steps:
    Spend: "Work elsewhere on the same account uses the five-hour window up."
    Tick: "The clock moves; Google refreshes the windows whose reset arrived, the
      weekly one perhaps late."
    Run: "A turn runs, or a due continuation is delivered: a Gemini window at zero
      fails it with agy's limit text and the worker starts the read; it may also
      end normally or fail for another reason."
    Answer: "One usage read answers with Google's windows as they are now, for every
      turn of the account waiting on it."
    ReadFails: "The usage read fails or times out, and the waiting limits are Unknown."
    Deliver: "The scheduled continuation is delivered once its instant passed."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-07T13:25:32.649Z
  config: tla/services/sdk/AntigravityLimit.cfg
  modelDigest: 10cde238dac5c6ddd5be7fd78588d3b565c66e33eb57bff37a17ea98884723d6
  states: 1252
  held:
    - TypeOK
    - OtherNeverLimited
    - ContinueAfterEveryReset
    - UnknownStaysUnknownRule
    - NoPastInstant
    - KnownIsTimed
    - ReadsBounded
    - Witness
    - ExhaustionEnds
  broke: []
  unchecked: []
---
# An Antigravity usage limit

Antigravity (`agy acp`, 1.5.25) gives Nessa no structured limit. Reading the
binary shows a failed turn answers `session/prompt`, after agy's own silent
retries, with a JSON-RPC error whose message is the upstream text ("You have
exhausted your quota on this model.", "5-hour usage limit reached", "5-hour
third-party usage limit reached"), most likely code `-32603`, with no `data`
naming a window or a reset. `usage_update` carries only the context window.
The windows live at Google and reach the machine only through
`agy usage --output-format json` (one round trip, about 2 s, no TTY):

| Bucket | Window | Group |
| --- | --- | --- |
| `gemini-5h` | `5h` | Gemini models (every model Nessa binds for Antigravity) |
| `gemini-weekly` | `weekly` | Gemini models |
| `3p-5h`, `3p-weekly` | `5h`, `weekly` | Claude and GPT models inside agy, which Nessa does not bind |

Each bucket has `remaining_fraction` and an RFC 3339 `reset_time`;
`1970-01-01T00:00:00Z` means Google does not report one. Each read refreshes
the quota summary at Google. This page is provisional until a live limit is
captured: the texts and the code come from the binary.

```mermaid
stateDiagram-v2
    [*] --> Running: send or delivered continuation
    Running --> Done: the turn ends normally
    Running --> Failed: the prompt failed without agy's limit text (ordinary retry, no read)
    Running --> Reading: the prompt failed with agy's limit text
    Reading --> Limited: Gemini windows at zero, every reset reported and after the gateway clock (timed)
    Reading --> Limited: an unreported reset, a past reset, no window at zero, or the read failed (Unknown)
    Limited --> Running: a timed limit's instant passed and the continuation is delivered
    Limited --> [*]: Unknown, or the person sends again
    Failed --> [*]
    Done --> [*]
```

## Who decides

| Owner | Decides | Does not decide |
| --- | --- | --- |
| Antigravity's error reader (`ErrorReading`, pure) | Whether a failure is a limit (agy's pinned texts), and the limit from the buckets it is handed | Anything that needs a process or a clock other than the one it is given |
| The worker | Whether to await a usage read: only when the reader's first answer is a limit and the profile has a usage port. It awaits inline, before the result is saved, with a 10 s bound (a Stop that arrives meanwhile is answered after it), then asks the reader again with the buckets and the clock | The limit |
| The usage port (the Antigravity process adapter, `AcpProfile::usage_port`) | Nothing: runs `agy usage --output-format json` with the agent's own launch environment, one in flight per account, nothing kept after it, and hands back the parsed buckets or a failure | |
| The profile | The plan from `session/new`, which it attaches to the limit (`UsageLimit::with_plan`) | |
| `UsageLimit` | The one place the reset instant and the plan live, saved with the turn's result (`snapshot/errors.rs`), projected to `ConversationUsageLimit` by `nessa-projection` | |

The reader stays pure: `UsageLimitFrame` gains `usage` (the parsed Gemini
buckets, absent on the first call) and `now_ms`. Every other agent ignores
both, so their answers and the AGENT-003 goldens do not change.
| Scheduled-message store | When the continuation is delivered ([usage-limit-continuation.md](usage-limit-continuation.md)) | |

## Rules

- **Only agy's limit text makes a limit.** The worker's rule is that the code
  decides, and text is diagnostic. agy gives no structured field, so for this
  agent its own limit texts, pinned with the version in the recording, are
  the decision fact, as Claude's SDK prefix list is (the comment on
  `provider_failure` in `worker.rs` changes to say so). A message that starts
  with "You have exhausted your quota on this model." or "5-hour usage limit
  reached" is a Gemini limit and makes the read; "5-hour third-party usage
  limit reached" names the other group, which Nessa never binds, so it is an
  Unknown limit with no read. Matching is by prefix on the message, case and
  all. Any other failure is ordinary: no read, ordinary retry, the real error
  shown. A text agy adds later falls into ordinary retry until it is recorded.
- **One read, and only after a limit.** At most one read per limit; turns of
  the account failing together share it, and a waiter whose worker goes away
  detaches without killing the read for the others
  ([one agy usage read per account](antigravity-usage-read.md)). Never on a
  timer or at start.
- **Only the Gemini group counts.** The `3p-*` buckets never stop a Nessa turn,
  and their 1970 resets never make a Gemini limit Unknown.
- **The latest reset wins.** Both Gemini windows at 0 means both must refresh.
  Kind: `FiveHour`, `SevenDay`, or the later one's when both; when Unknown,
  the text's window (`FiveHour` for the five-hour text, else `Unspecified`).
- **Unknown stays Unknown.** A Gemini window at 0 with no reported reset, a
  reset not after the clock the worker reads (`nessa_timer::clock`, the
  gateway's own on a local turn; the runner's in a sandbox), no Gemini window
  at 0 (already refreshed, or refused just above 0), or a failed read makes
  the limit Unknown. The scheduler stays the authority on scheduling: it
  still requires the instant to be after the gateway clock, so an instant that
  passes between the read and the plan is timed, unscheduled and shown as
  "Resets ..." the same way as a Claude limit whose reset passed.
- **A Stop during the read changes nothing.** agy already ended the turn with
  its limit text; the read only times the reset. The worker settles the
  failure before it takes its next message, so a Stop that arrives meanwhile
  waits at most the 10 s bound and finds the turn ended as a limit.
- **The instant is checked as for every agent.** It is kept only inside
  2024-01-01 through 2100-01-01 UTC.
- **The plan rides with the limit.** `session/new` (and `session/load`)
  answers `_meta.antigravity.tier` (`name`, `upgradeUri`). The profile keeps it
  for the session; a change of plan mid-session shows from the next opening. A
  limit carries `plan.name` (at most 80 characters) and `plan.upgradeUrl`
  (only an `https` URL of at most 512 bytes, else dropped), checked in the SDK
  and again in the client. They are saved with the turn's result (absent in
  older saves), cross the wire as `ConversationUsageLimit.planName` and
  `upgradeUrl`, and the limit row shows "Google AI Pro" and an Upgrade link
  that opens in the browser.

## Model

`AntigravityLimit.tla` follows a turn on one account through the two Gemini
windows and the other group's (held at zero with no reported reset) over a
short clock. Google refreshes a window at its reset, the weekly one perhaps
late; other work can spend the five-hour one at any moment, including during
the read. Sharing one read between turns is its own model,
[one agy usage read per account](antigravity-usage-read.md).

| Rule | Meaning |
| --- | --- |
| `OtherNeverLimited` | A failure without agy's limit text is never a limit |
| `ContinueAfterEveryReset` | A continuation comes only after every window its read found at zero reached its reported reset |
| `UnknownStaysUnknownRule` | A timed limit has no window at zero without a reported reset |
| `NoPastInstant` | A timed limit's instant is after the gateway clock at the read |
| `KnownIsTimed` | When every Gemini window at zero reports a future reset, the limit is timed |
| `ReadsBounded` | Never more usage reads than limits |
| `ExhaustionEnds` | A timed limit inside the horizon is continued |

Negative controls (`scripts/state-docs/probes/antigravity-limit.mjs`): taking
the earlier reset, reading 1970 as an instant, counting the other group,
reading after every failure, and keeping a past reset each break the rule
named above, and a witness shows a continuation is delivered.
