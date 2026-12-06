---
id: gateway-github-installation-tokens
title: "A team's git credential is a fresh installation token of a connector it
  still has"
kind: statechart
status: proposed
parent: gateway
summary: "git in a team chat's sandbox asks the leader for a credential
  (gitCredential.mint). The leader answers with an installation token of the
  GitHub App connector the chat's profile has for that host, minted from the
  organization's own App key: one mint per installation at a time, a cached
  token only while it has five minutes left, and connector.use asked again after
  the token is in hand, so a detach during the mint is not answered with a
  token."
sources:
  - crates/nessa-gateway/src/github/infrastructure/installation_tokens.rs
  - crates/nessa-gateway/src/sandbox_runner/mints.rs
  - crates/nessa-conversation/src/application/service/team_connector_use.rs
  - docs/design/logical-gateway/enterprise-contracts.md
sourceRevision: "58b718f5914bf5764451af846f89842187c8c1b8"
diagramLinks: {}
model:
  spec: tla/services/gateway/GithubInstallationTokens.tla
  config: tla/services/gateway/GithubInstallationTokens.cfg
  steps:
    Ask: "git asks for a credential; the leader asks connector.use for the chat's
      profile and the host's connector."
    Take: "The caller takes the cached token when it has the margin left, or waits
      on the installation's one mint, starting it when none runs."
    Minted: "GitHub answers the mint; every waiting caller gets the token, and the
      cache keeps it."
    MintFailed: "The mint fails; every waiting caller is refused."
    Issue: "The token goes back to git if it still has the margin and connector.use
      allows it again, or is taken again when it lost its margin."
    Tick: "Time passes."
    Detach: "An admin detaches the connector from the profile."
modelCheck:
  sourceRevision: "58b718f5914bf5764451af846f89842187c8c1b8"
  checker: tlc-1.7.4
  date: 2026-12-06T13:24:27.938Z
  config: tla/services/gateway/GithubInstallationTokens.cfg
  modelDigest: bdb2e138c23e95a4a538bf785cb31f553b16ba255613dec062fde4ac61abb7a0
  states: 1079
  held:
    - TypeOK
    - FreshAtHandout
    - AttachedAtIssue
    - OneMintAtATime
    - Witness
  broke: []
  unchecked: []
---
# A team's git credential is a fresh installation token of a connector it still has

A team chat that runs in an org sandbox clones and pushes through
`nessa-git-credential`, which asks the leader over the runner channel
(`gitCredential.mint`). The leader answers with an installation token of the
GitHub App connector that the chat's profile has for that host. The token is
minted from the organization's own App key (secrets store, org scope
`github-app:<app id>`), is valid for an hour at GitHub, and is kept in the
leader's memory.

```mermaid
stateDiagram-v2
    [*] --> Checked: Ask (connector.use allowed)
    [*] --> Done: Ask (refused)
    Checked --> Got: Take (cached, margin left)
    Checked --> Waiting: Take (no usable token)
    Waiting --> Got: Minted
    Waiting --> Done: MintFailed
    Got --> Done: Issue (connector.use again)
    Got --> Checked: Issue (margin lost)
```

## Rules

- `FreshAtHandout`: every token handed out has at least the margin (five
  minutes) left when it leaves the leader, so git never starts a push with a
  token about to lapse.
- `AttachedAtIssue`: a token is handed out only while the chat's profile
  still has the connector. A check made before the mint holds only for that
  moment, so `connector.use` is asked again once the token is in hand.
- `OneMintAtATime`: one mint of an installation is in flight at a time,
  whatever number of callers ask together.

A token handed out stays valid at GitHub until it expires, after a detach
too: GitHub has no revocation of a token by its installation. A chat that
loses the connector gets no new one, because `connector.use` is asked after
every mint.

## Scenario

Two callers of one installation, a token lifetime of three ticks with a
margin of two, a clock to three, at most two mints, and an admin who may
detach the connector at any point.

## Adversary actions

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Take`: two callers find no token together | `SingleFlight` | Let every caller without a token post its own mint | `OneMintAtATime` |
| `Tick`: the cached token nears its expiry | `CacheMargin` | Hand out a cached token until it has expired | `FreshAtHandout` |
| `Detach`: an admin detaches the connector while the mint runs | `DecideAfter` | Ask connector.use only before the token is fetched | `AttachedAtIssue` |
| `Tick`: time passes between the mint and the answer | `FreshAtIssue` | Hand out a fetched token without a second look at its expiry | `FreshAtHandout` |

## Negative controls and witnesses

Each probe in `scripts/state-docs/probes/github-installation-tokens.mjs` edits
the spec in memory.

| Probe | Expected to break |
| --- | --- |
| Let every caller without a token post its own mint | `OneMintAtATime` |
| Hand out a cached token until it has expired | `FreshAtHandout` |
| Ask connector.use only before the token is fetched | `AttachedAtIssue` |
| Hand out a fetched token without a second look at its expiry | `FreshAtHandout` |
| Witness: two callers share one mint | `Witness` |
| Witness: a cached token is handed out after a mint | `Witness` |
| Witness: a detach during a mint refuses the waiting caller | `Witness` |
