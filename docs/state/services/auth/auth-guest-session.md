---
id: auth-guest-session
title: Reach a teammate's personal chat as a guest
kind: statechart
status: proposed
summary: A teammate reaches a chat shared from someone's own gateway P through a
  guest key their own gateway holds. Each session carries a statement the org's
  gateway signed for that key (who holds it, still in the org, their teams, five
  minutes at most). P checks it, keeps the newest, stores nothing about the
  teammate, and asks Cedar with the statement's person and teams.
parent: auth
sources:
  - docs/state/tla/services/auth/GuestSession.tla
diagramLinks: {}
model:
  spec: tla/services/auth/GuestSession.tla
  config: tla/services/auth/GuestSession.cfg
  steps:
    Init: P is linked to the org, nothing is shared, no session holds a statement,
      and Kai is in the org and in team T.
    SetShareK: Someone in the owner shares the chat with Kai, or stops.
    SetShareT: Someone in the owner shares the chat with team T, or stops.
    SetKaiActive: An org admin removes Kai from the org or adds Kai back. Nothing reaches P.
    SetKaiInT: An org admin removes Kai from T or adds Kai back. Nothing reaches P.
    SignKai: The org's gateway signs a session statement for Kai's key from its
      registry now. Kai keeps it after it expires.
    Present: A session hands P a statement, perhaps late, stolen, or signed by
      another org's key; P keeps it only if it accepts it.
    Tick: Time passes; statements age from their signing and a session whose
      statement expires closes.
    Read: A guest session reads; P asks Cedar first.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T10:35:47.227Z
  config: tla/services/auth/GuestSession.cfg
  modelDigest: 3d26b9d94ae03ddc6b139c62ac5928f20fcd7c834a5ccb9889f65e514eaaeb7b
  states: 1236
  held:
    - TypeOK
    - ReachBounded
    - EveReachesNothing
    - NoSessionPastExpiry
  broke: []
  unchecked: []
---
# Reach a teammate's personal chat as a guest

Someone shares a chat that runs on their own gateway P (their laptop or Cloud Box) with a teammate, or a team, of their organization. The teammate signs in to the organization's gateway O, never to P. Their own gateway holds a dedicated guest key and bridges their window's session to P. The chat never moves. This is enterprise piece 2, track G, built on [share work](auth-resource-shares.md); the plan is `/mnt/project-files/enterprise-track-g/plan.md`.

Authorities, each read where it is used and never copied:

- O's registry: who holds a guest key, that they are still in the organization, and their teams (transitive). It is read only when O signs a session statement.
- P's registry: the org link, O's keys, written only by P's owner.
- P's grant store: the shares, whose subjects name the organization's people and teams by the organization ([share work](auth-resource-shares.md)).
- The statement a session holds: the newest one P accepted, dropped with the session when it expires. Nothing about the teammate is written on P.

```mermaid
stateDiagram-v2
    [*] --> Opening
    Opening --> Live: a statement P accepts
    Opening --> [*]: none, or refused
    Live --> Live: a newer statement replaces it
    Live --> [*]: the statement expires, or the owner unlinks
```

P accepts a statement only when O's key signed it (one of the org link's keys), it names the key this session's handshake proved, it names P's own key and the `guest-session` kind, it has not expired, and it is newer than the one held (registry revision, then signing time). A new session for a person who already holds one, from any socket or key, must not be older than the statement held: reconnecting with an older statement cannot roll back the person's teams. The session then reaches as `org:<org>/<person>`, a member of the organization while the statement says so, with the statement's teams as its parents. Cedar's `guest.share_only` refuses every guest ask no share admits.

## Journal

Guest records are part of the gateway's one session journal (`conversations/audit/sessions`, see [the session journal](#the-session-journal)), with `sessionKind: guest` and a `guest` block. For guests, P keeps one durable record for each step that changes who can reach the owner's chats: a session entered, refreshed or ended, and a statement O signed that P refused (another key or gateway, too early, expired, older). Entering and refreshing write the record before the step takes effect, so a session whose record cannot be kept does not open. The end is written when the socket that held the session closes, with the last statement P accepted for it and why it ended: `closed` (the connection went away), `expired`, `replaced` (a newer session of the same person), or `unlinked`, which also names the owner who unlinked. The roster keeps that statement until the socket releases its slot. Every entered, refreshed and refused record also keeps the groups of the statement it is about, so the journal shows what each refresh added or removed after the roster has let the session go. Every record names its session (`sessionId`, the slot's own credential `guest:<key>.<n>`). The roster mints it inside the entry's transition, before the entry is journaled, and refresh, end and refusal records carry the same id. A refused entry gets an id of its own. So two sockets of the same key, or an end written after the next session began, can never be confused. A statement O did not sign leaves no record: anyone can present one, and a log line is enough. A guest call that is allowed is a log line only, like every other session's; what a guest reads through a share is the share's own use record. A denied call is a durable `denied` record, as for every session.


### The session journal

Every session the gateway serves, a person's, an app's or a guest's, writes to the same journal, following common practice (OWASP Logging Cheat Sheet; one sign-in log for members and guests). Each record names its `sessionKind`, `sessionId`, credential, principal and organization, and its `event`:

| Event | When | Durable before it takes effect |
|---|---|---|
| `entered` | a socket's sign-in succeeded | yes: a session whose entry cannot be journaled closes with 4010 |
| `refreshed` | a guest statement was replaced | yes |
| `refused` | a sign-in named a credential that was then refused (revoked, expired, inactive membership, wrong identity, a guest statement P would not accept), or an app proved its credential while blocked or half removed (`plugin_blocked`, `plugin_not_installed`) | no; a proof that names no credential is a log line only |
| `denied` | a call the session made was refused as forbidden, an app's issue call was refused because Cedar does not let the app reach that issue's project, or an app's session was ended because the app is blocked or half removed: `method` is the call it made, or `connection.authenticate` or `session.recheck` | no; written beside the answer or the close |
| `ended` | the socket let the session go, with why (`closed`, `expired`, `replaced`, `unlinked`) | no; written as the socket closes |

Allowed calls are log lines only. The socket owns its journal handle (`SocketJournal` in the gateway); one handle writes entry, denials and end, so a session cannot have an end without its entry.

## One slot, one credential

The roster gives each held session its own credential, `guest:<key>.<slot>`, and every check of a socket's standing, expiry and refresh looks the session up by that credential. A second socket that proves the same key gets a new slot and a new credential, so the first socket finds nothing and ends, even though both proved the same key.

## No registry entry

A guest has no credential in P's registry, and the registry never issues a `guest:` credential, so it answers for one without looking: a guest is never the owner's phone. Paths that only a registry credential can use (waiting reviews, remembered rules, usage settings) are not offered to guests: the waiting-review publisher does not start for a guest socket, and the rest are outside the guest method set. The guest socket tests run against a registry that refuses guest credentials, as the real one does, so a guest path that still asks the registry fails there.

## One transition at a time

Entering, refreshing, unlinking and a socket letting its session go each run as one roster transition: the roster hands out one transition at a time, and holding, refreshing, releasing one slot and releasing everyone take it as an argument. A closing socket releases its slot from a task that waits for the transition, so a refresh already under way finishes, and is journaled, before the end is. Inside it, P checks the link and the held statement, commits the journal record, then publishes to the roster, so nothing can change in between. Shared-use checks and effects (a tool call a shared turn asks for, a note, a command's effect) hold the roster still for reading, before the registry and the share guard, so a refresh that removes a team lands before such a check or after its effect, never between: an unlink cannot land between an entry's link check and its hold, and two refreshes cannot both be journaled when only one is kept. Guests on one personal gateway are few and enter every few minutes, so one at a time costs nothing that matters.

A transition, once begun, finishes whatever its caller does. The roster gives a transition out only through `transact`, which runs the work as its own task: a handshake that times out, a socket that closes or a request that is dropped while the journal is being written stops waiting for the answer, not the transition. So a journaled entry is always held, and the session it holds is owned by a release that records its end even when nobody took the answer (`a_transition_its_caller_gave_up_on_still_settles`). Outside the roster's crate there is no other way to get a transition, so a caller cannot run one inside a future that can be dropped halfway.

## Rules

- `ReachBounded`: a guest reads only as the rule allows: Kai, through a share naming Kai or a team Kai is in, allowing a lag of at most one statement's life after Kai leaves the organization or the team.
- `EveReachesNothing`: Eve, whom nothing names and who is in no shared team, reads nothing, whatever statement she presents (Kai's, another organization's, her own).
- `NoSessionPastExpiry`: no session holds a statement past its life.

Keeping the newest statement is not a safety rule: an older one still bounds the lag by its own expiry, and the model confirms that removing the check breaks nothing. It only stops a session's teams from flapping. The gateway and kind checks are not in the model (Eve cannot use a statement for another gateway without its key, which the key check already refuses); Rust tests cover them.

## Model coverage

Two guest keys, one share naming Kai and one naming T (read only here), a statement life of two ticks. Turns, settling and unlinking are in [stop a guest's turn](auth-guest-settle.md). Deadlock checking is off.

## Negative controls

`scripts/state-docs/probes/guest-session.mjs` removes one check at a time; each must break a rule:

- accept a statement another organization's key signed
- accept a statement for another key
- accept an expired statement
- let O sign for someone who left the organization
- let guest membership read without a share
