---
id: gateway-model-egress
title: "Send a turn's model requests through the cell's egress proxy"
kind: statechart
status: proposed
parent: gateway
summary: "Every model request of a team turn goes through a proxy that holds the
  keys, checks a per-turn token, and charges the payer fixed at turn start: the
  owning team's key, or the org key it falls back to."
sources:
  - docs/state/tla/services/gateway/ModelEgress.tla
  - docs/adr/todo/1705-logical-gateway-per-organization.md
  - crates/nessa-conversation/src/application/service/sending/turn_origins.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/ModelEgress.tla
  config: tla/services/gateway/ModelEgress.cfg
  steps:
    StartTurn: "The leader starts a turn and fixes its payer in the turn record."
    Successor: "After a leader change the new leader resumes an interrupted turn as
      a successor turn whose record inherits the predecessor's turn facts."
    EndTurn: "The turn ends and its token is revoked at the proxy."
    Acquire: "A new leader takes the lease at epoch 2."
    RefreshCache: "The proxy refreshes its cached epoch from the lease store."
    Kill: "The runner kills the processes of an ended run."
    ChangeProfile: "The team key is set or removed."
    Forward: "A request reaches the proxy, which checks the token, takes a permit
      and forwards it."
    Settle: "The provider's usage arrives and the proxy writes the ledger row."
    Lose: "No usage arrives; the permit is forfeit and the row carries the
      reservation."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T12:00:04.879Z
  config: tla/services/gateway/ModelEgress.cfg
  modelDigest: 5e430a9d40a9091b58a3418c4840e274982cb104a888ae4b556436a7b3f3f261
  states: 1842
  held:
    - TypeOK
    - PayerFixedAtTurnStart
    - NoForeignToken
    - DeadTokenOnlyWhileCacheStale
    - Witness
  broke: []
  unchecked: []
---
# Send a turn's model requests through the cell's egress proxy

Agents in a team sandbox call the model provider through a proxy in the cell
(`ANTHROPIC_BASE_URL`, Codex `base_url`). The proxy holds the API keys, so no
key enters a sandbox. It is its own cell component, not part of the leader.
It sees every request and every response, so it is the one place that can
charge the right account and keep a budget.

Who pays is decided once per turn, and never by who started it: the owning
team pays. The team's `model_use` names its own API key, or nothing, in
which case the org key is the fallback. The leader reads it at turn start
and writes the payer (team key or org fallback) into the turn's start
record; setting or removing the team key afterwards does not change a
running turn. The initiator is recorded for attribution only.

## One request

Take a turn Ana started in a team chat whose team has no key of its own.

1. At turn start the leader writes the payer (the org key, as the team's
   fallback) into the turn record and registers a token at the proxy bound to (conversation, turn,
   epoch, initiator, payer) and to the sandbox's workload identity.
2. The agent fetches the token through a credential helper (Claude
   `apiKeyHelper`, a Codex provider auth command). The process may outlive
   the turn; the token does not.
3. A request reaches the proxy. The proxy checks the caller's workload
   identity, that the token was not revoked by turn end, and the token's
   epoch against the lease store's epoch, which it caches for at most one
   TTL.
4. It takes a budget permit on the payer's account, keyed (org, payer
   account, scope): the reservation W is the request's worst case (counted
   input at the cache-write price plus `max_tokens` at the output price). The
   permit is admitted only if settled spend plus open reservations plus W
   stays within the limit. This is the only version-checked write.
5. It forwards the request with the payer's key, under its own id for this
   upstream request.
6. The provider's usage arrives (input, output, cache read, cache write). The
   proxy writes the ledger row itself, keyed (conversation, turn, request id),
   idempotent on that key, and frees the permit. The row carries the org,
   the owning team, the initiator, the payer account (from the token) and
   the cost. The ledger is its own scope with no leader fence (plan contract
   3's one exception): it writes the row even when the turn has ended or the
   epoch moved meanwhile, because that spend happened.
7. If no usage ever arrives, the permit is forfeit and the row carries W.

```mermaid
stateDiagram-v2
    [*] --> Checking: request with turn token
    Checking --> Refused: wrong workload, revoked, epoch below cached epoch, epoch above the refreshed term
    Checking --> Admitting: token valid
    Admitting --> Refused: settled + reserved + W over limit
    Admitting --> InFlight: permit W written (version-checked) / forward under the proxy's id
    InFlight --> Settled: usage arrives / row (key, payer from token, cost) written, permit freed
    InFlight --> Forfeit: no usage / row with W, permit forfeit
    Settled --> [*]
    Forfeit --> [*]
```

## What the model shows about the design

- **The request id must be the proxy's own id for each upstream request.**
  An agent retries a timed-out request under its own id. Keyed by that id,
  the retry's usage is dropped as a duplicate; keyed by turn alone, every
  second request is.
- **The budget bound is exact.** With the reservation, spend on an account
  never exceeds `Limit + floor(Limit / W) * (Cmax - W)`, where `Cmax` is the
  most one request can really cost. When W is a true worst case that is
  `Limit`. It is not a true worst case for anything priced outside tokens
  (server-side tools such as web search, long-context price tiers), and then
  a forfeit row of W also undercounts.
- **The epoch cache leaves a window.** Within one TTL after a leader change
  the proxy still forwards for the interrupted run's own process with its old
  token. That spend is charged to the same payer and gets its row, but "no
  request forwarded with a dead token" holds only outside that window.
- **A successor turn inherits its predecessor's facts.** After a leader
  change the interrupted turn is resumed as a successor turn (a new execution
  and run; the new leader never re-mints for the old run). The successor's
  record copies the predecessor's `HostTurnFacts`; admission never recomputes
  them for a turn whose resumption names a predecessor. A successor that
  re-reads `model_use` changes who pays mid-turn.
- **Outbound key injection per sandbox is not this port.** Injection applies
  to every process in the sandbox, so a leftover process of Ben's turn is
  charged to the turn live now. It can only inject the proxy's address,
  never the per-turn token.

## Who the initiator is

The payer does not depend on it. The initiator is still recorded on every
ledger row for the admin usage view, resolved through the saved chain
`turn_origins.rs` reads and plan contract 19: grant, app and event turns
are initiated by the principal who created them; agent, continued, resumed
and auto-pick turns inherit the initiator of the turn that caused them.

## Bounded rule model

The spec follows one chat: two people, two turns run one at a time, one leader change with a successor turn, the team key set or removed at any time, processes that outlive their turn until killed, a caller outside the sandbox holding any leaked token, and a proxy whose epoch cache lags. The provider effect log has one record per upstream request with the ghost truth of which run's process sent it and its real cost; the ledger is separate. This page checks the identity rules with one forward per behaviour: each is a property of one forward, reading only write-once facts, and an earlier forward can only block a later one. Ledger and budget rules have their own pages.

A `scenario` variable is chosen at Init and never changes, so one page checks several scopes side by side. This page's scenarios:

- `identity`: Two people, two turns, one forward per behaviour, requests that cost at most 1.

The model's pages:

- [Send a turn's model requests through the cell's egress proxy](model-egress.md) checks scenarios `identity` and holds `TypeOK`, `PayerFixedAtTurnStart`, `NoForeignToken`, `DeadTokenOnlyWhileCacheStale`.
- [One ledger row per model request, spend within a stated bound](model-egress-budget.md) checks scenarios `ledger`, `excess`, `twopermits` and holds `TypeOK`, `OneRowPerReservedForward`, `BudgetBound`.

## Adversary actions

Each row is an action of the model that the design text gives an adversary
or a fault, the defence that stops it, and the negative control that removes
that defence and must break the named rule.
`scripts/state-docs/adversary-actions.test.mjs` checks that each action and
defence is in the model and that the control removes the defence.

The budget's adversary actions are on [model-egress-budget.md](model-egress-budget.md).

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Forward`: a leaked token is presented from outside the sandbox | `WorkloadBound` | Accept a token from outside the sandbox (one epoch) | `NoForeignToken` |
| `Forward`: a process of another person's turn in the same sandbox sends a request | `PerUserToken` | Inject the key per sandbox, not per turn user | `NoForeignToken` |
| `ChangeProfile`: the team key is set or unset while a turn runs | `PayerFromToken` | Re-read model_use on every request | `PayerFixedAtTurnStart` |
| `StartTurn`: a second person's turn starts in the same conversation and epoch | `TokenTurnBound` | Mint one token per conversation and epoch | `PayerFixedAtTurnStart` |
| `Successor`: a leader change resumes the turn after the profile changed | `SuccessorInheritsFacts` | Recompute the payer for the successor turn after a leader change (one turn) | `PayerFixedAtTurnStart` |
| `Acquire`: a new leader takes the lease while the old run's processes keep sending | `ProxyEpochFence` | Never check the token's epoch at the proxy (one turn) | `DeadTokenOnlyWhileCacheStale` |

## Negative controls and witnesses

Each probe in `scripts/state-docs/probes/model-egress.mjs` edits the spec in memory: it turns one
defence definition off, or puts a claim the model must be able to break into
the `Witness` slot (a witness shows a hard interleaving is reached, so the
invariants are not vacuous). Every probe narrows `ControlScope` to its
scenario; one whose counterexample needs only part of that scenario narrows it
further, so the rules it does not break are still checked under the 2,000-state
cap. The narrowing is named in the probe.

| Scenario | Probe | Expected to break |
| --- | --- | --- |
| `identity` | Mint one token per conversation and epoch | `PayerFixedAtTurnStart` |
| `identity` | Inject the key per sandbox, not per turn user | `NoForeignToken` |
| `identity` | Accept a token from outside the sandbox (one epoch) | `NoForeignToken` |
| `identity` | Re-read model_use on every request | `PayerFixedAtTurnStart` |
| `identity` | Recompute the payer for the successor turn after a leader change (one turn) | `PayerFixedAtTurnStart` |
| `identity` | Never check the token's epoch at the proxy (one turn) | `DeadTokenOnlyWhileCacheStale` |
| `identity` | Finding: a dead-epoch token is forwarded while the cache is stale | `Witness` |
| `identity` | Witness: a forward at epoch 2 | `Witness` |
| `identity` | Witness: a forward charged to the team's own key | `Witness` |
| `identity` | Witness: a forward charged to the org key when the team sets none | `Witness` |
| `identity` | Witness: a forward in the second turn | `Witness` |
