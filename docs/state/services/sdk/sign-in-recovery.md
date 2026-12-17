---
id: sdk-sign-in-recovery
title: Ask to sign in again when an agent's login expires
kind: statechart
status: implemented
parent: sdk
summary: A provider error is a sign-in failure when ACP's -32000 says so, or
  when the pinned harness's own structured field does (Claude's errorKind,
  Codex's codexErrorInfo). A sign-in failure is final, so the turn is not
  resumed and fails once; the chat shows one card that signs the agent in and
  sends the message again.
sources:
  - docs/state/tla/services/sdk/SignInRecovery.tla
  - crates/nessa-sdk/src/infrastructure/acp/executions/authentication.rs
  - crates/nessa-sdk/src/infrastructure/acp/executions/worker.rs
  - crates/nessa-sdk/src/application/agent_execution/agents/error.rs
  - crates/nessa-projection/src/projection.rs
  - src/provider-authentication/model/recovery.ts
  - src/provider-authentication/ui/provider-sign-in.tsx
  - src/provider-authentication/ui/agent-mark-card.tsx
  - src/desktop/workspace/ui/transcript/provider-sign-in.tsx
diagramLinks: {}
model:
  spec: tla/services/sdk/SignInRecovery.tla
  config: tla/services/sdk/SignInRecovery.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-02T02:24:12.158Z
  config: tla/services/sdk/SignInRecovery.cfg
  modelDigest: c791d1131a3213483bf8b8200efc89ac1665ef5423c81275e88817c2279910f4
  states: 418
  held:
    - TypeOK
    - ClassIsTruth
    - SignInShownOnce
    - SignInIsFinal
    - CardOnlyForSignIn
    - CardRetiredBySend
    - SignInKeepsCard
    - ResumesBounded
  broke: []
  unchecked: []
---
# Ask to sign in again when an agent's login expires

An agent whose login expired fails every turn before it starts. Signing in
again is the only fix, so Nessa must say so once and not try the turn again.

Claude's harness (claude-agent-acp 0.76.0) does not always answer an expired
OAuth login with ACP's `-32000` Authentication required. When the Claude
Agent SDK marks the assistant message `error: "authentication_failed"`, the
harness answers `-32603` Internal error with `data.errorKind` set to that value
and the text "Failed to authenticate: OAuth session expired…". Codex's harness
(codex-acp 1.12.0) does the same with `data.codexErrorInfo: "unauthorized"`
(or an HTTP 401) when Codex was given its credentials. Read as a generic
provider failure, both were work still owed: the gateway resumed the turn
three more times and the chat showed four failures and no sign-in card.

## Who owns what

| Fact | Owner | Rule |
| --- | --- | --- |
| Whether a frame is a sign-in failure | the ACP adapter, by the profile's error wire (`authentication.rs`) | `-32000` on every profile; Claude's `errorKind` `authentication_failed` or `oauth_org_not_allowed` on the Claude wire; Codex's `unauthorized` or a 401 without `willRetry`, or a typed session failure of category `access` on the prompt result, on the Codex wire. Text is never read. |
| Whether the turn is resumed | `AgentError::leaves_work_owed` | a sign-in failure owes nothing and is never resumed |
| Whether the card shows | the window's recovery check (`offersAuthenticationRecovery`) | the latest input was refused for sign-in and no newer input was sent |
| What the card says | `SIGN_IN_AGENTS` | one table: the agent's name and its login command |
| Signing in | the agent's own login, opened by the desktop host | an external flow: it does not retire the card |
| Try again | the desktop transcript | sends the refused words as a new message, which retires the card |

## States and events

```mermaid
stateDiagram-v2
    [*] --> Running
    Running --> FailedOwed: provider error, not a sign-in frame
    FailedOwed --> Running: resume (at most 3 times)
    Running --> FailedSignIn: -32000, or the harness's own sign-in field
    FailedSignIn --> FailedSignIn: sign in (card stays)
    FailedSignIn --> Sent: Try again or a new message (card retired)
    FailedOwed --> Sent: a new message
```

## Bounded rule model

[SignInRecovery.tla](../../tla/services/sdk/SignInRecovery.tla) lets every
profile wire meet every frame shape: either code, and each structured field
including Codex's retrying `unauthorized` and the other harness's field. It
checks that the adapter's class is what the harness meant (`ClassIsTruth`),
that a sign-in failure is shown once and never resumed (`SignInShownOnce`,
`SignInIsFinal`), that the card shows only for a sign-in failure and only
until the person sends again (`CardOnlyForSignIn`, `CardRetiredBySend`), and
that signing in alone does not retire it (`SignInKeepsCard`).

Negative controls in `scripts/state-docs/probes/sign-in-recovery.mjs` restore
the old classification (Claude's field ignored), resume a sign-in failure,
read Codex's retrying `unauthorized` as final, let a profile without a wire
read Claude's field, and let signing in retire the card. Each breaks its rule.

## Where it is tested

- `crates/nessa-sdk/tests/infrastructure/acp/executions/authentication.rs`:
  each wire against each frame.
- `scripts/mcp-test-server/scripted-scenario.test.mjs`: the scripted harness
  sends each harness's real expired-login frame.
- `verification/eval/turns/stories/agentsel-sign-in-card-then-try-again.ts`:
  checks expired-login and `-32000` refusals, one failure, no resume, and the
  sign-in card with Try again and follow-up retirement.
- `verification/eval/turns/stories/agentsel-provider-sign-in-card-layout-and-retry.ts`:
  the card's layout, Sign in and Try again in the real transcript.
