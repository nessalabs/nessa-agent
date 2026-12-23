---
id: gateway-agent-sign-in-evidence
title: Say an agent needs signing in after its login was refused
kind: statechart
status: implemented
parent: gateway
summary: Setup asks whether an agent can start here. A credential that exists
  can still be refused, for example an expired OAuth login that cannot be
  refreshed. The gateway remembers the newest turn result per agent, and
  readiness says sign in while the newest result is a sign-in refusal and the
  credential has not changed since it was seen.
sources:
  - docs/state/tla/services/gateway/AgentSignInEvidence.tla
  - crates/nessa-gateway-machines/src/agents/domain/value_objects/sign_in_evidence.rs
  - crates/nessa-gateway-machines/src/agents/application/sign_in_evidence.rs
  - crates/nessa-gateway-machines/src/agents/application/readiness_cache.rs
  - crates/nessa-gateway-machines/src/agents/infrastructure/local.rs
  - crates/nessa-conversation/src/application/service/sending/resumption.rs
model:
  spec: tla/services/gateway/AgentSignInEvidence.tla
  config: tla/services/gateway/AgentSignInEvidence.cfg
  steps:
    Settle: A turn on the agent settles. It worked, or the agent refused it for
      sign-in, depending on whether the credential still works.
    Observe: The gateway reads that settled turn. A sign-in refusal also reads the
      credential's version at that moment. Only a turn newer than the one
      already kept replaces it.
    Expire: The credential stops working without changing, as an expired OAuth login
      that cannot be refreshed does.
    SettleSameMoment: Another turn on the agent settles in the same millisecond as
      the last one, as two conversations can.
    SignIn: The person signs in again, which writes a new credential version.
diagramLinks: {}
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-02T09:22:03.776Z
  config: tla/services/gateway/AgentSignInEvidence.cfg
  modelDigest: d93a6010fed011c8ac4fe300cdb84033137045e57edbb4f3126b1e32d7fa8704
  states: 822
  held:
    - TypeOK
    - KeepsNewest
    - SameMomentWorkedWins
    - WorkedMeansReady
    - RefusedUnchangedMeansNeeds
    - SignInClears
    - NoEvidenceIsReady
  broke: []
  unchecked: []
---
# Say an agent needs signing in after its login was refused

Setup (`GET /onboarding/agents`) asks the machine whether each agent can
start. For sign-in it can only ask whether a credential exists: Claude's
`.credentials.json` or keychain item, Codex's own status, or the key Nessa
stores. An OAuth login that expired and cannot be refreshed still exists, so
the machine says yes. Only a turn finds out it no longer works, and since the
sign-in card change that turn is marked as needing sign-in and is not retried.

This page is how setup learns what that turn learned. Setup reads it through
the [agent readiness cache](agent-readiness-cache.md): the store tells its
followers whenever it keeps a newer turn, and the cache probes again.

## Who owns what

- **Whether a credential exists, and its version**: the machine probe. The
  version is opaque: the credential file's modified time and size, the
  keychain item's modified date, or a digest of the key Nessa stores. It
  changes when the person signs in again.
- **What the newest turn on an agent said**: the gateway's sign-in evidence,
  one entry per agent, fed by the conversation service after every turn
  settles. Each report names the settled execution and the agent whose
  opening ran it, never the conversation's current agent, so a switch to
  another agent cannot carry an old refusal over to it. A turn is kept only if it settled later than the one already
  kept, so a slow report about an older turn never replaces a newer one.
- **What setup shows**: readiness, which is the probe's answer unless the
  kept turn is a sign-in refusal and the credential's version is the one read
  when that refusal was seen. A refusal seen when no version could be read
  leaves the probe's answer, because nothing could then say it changed.

## States

| Evidence for an agent | What is true | Readiness when the probe says ready |
| --- | --- | --- |
| none | No turn has settled since the gateway started. | ready |
| worked | The newest settled turn ran. | ready |
| refused at version v | The newest settled turn was refused for sign-in, and the credential was at v when that was seen. | needs-authentication while the credential is still at v, ready once it moves |

```mermaid
stateDiagram-v2
  [*] --> none
  none --> worked: a newer turn worked
  none --> refused: a newer turn was refused for sign-in
  worked --> refused: a newer turn was refused for sign-in
  refused --> worked: a newer turn worked
  refused --> refused: a newer refusal, read at the current version
```

## Rules

- **KeepsNewest**: the kept turn is the newest one observed, whatever order
  the reports arrived in.
- **SameMomentWorkedWins**: of turns settled in the same millisecond, one
  that worked outranks a refusal, whichever report arrives first, so a tie
  never leaves setup saying sign in after a turn worked.
- **WorkedMeansReady**: after a turn that ran, the evidence never says sign in.
- **RefusedUnchangedMeansNeeds**: after a sign-in refusal, setup says sign in
  until the credential changes.
- **SignInClears**: once the credential has changed since the refusal was
  seen, setup goes back to the probe's answer.
- **NoEvidenceIsReady**: with no settled turn, setup is the probe's answer.

The version is read when the refusal is observed, not when the turn ran. A
person who signs in again between those two moments is told to sign in once
more, until their next turn works. That window is the time between a turn
settling and the gateway reading it, and the rules above hold through it.

Nothing is kept across a gateway restart: the first turn after it decides
again.
