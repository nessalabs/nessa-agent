# One leader per shared deployment

## User intent

A team's gateway runs as two or more replicas on one database so that losing
one machine loses no work. People keep using it while the leader changes:
a leader that dies or freezes is replaced by another replica, every chat
stays readable, a turn that was cut off is carried on, and an old leader that
wakes up late never writes over what its successor did. A person connected to
a standby replica is served through it, and is told "come back" only when a
leader is handing over on purpose.

Source: [One leader per org deployment, fenced at every store](../../../docs/state/services/gateway/deployment-leader.md):

- "One gateway process per org deployment holds the lease at epoch E. On
  acquire it raises every store's own fence, then replays [...]; a paused
  leader's late writes, commands and outputs are dropped by epoch, and a
  restarted replica leads again only at a new epoch." (summary)

Source: [Leader relay](../../../docs/state/services/gateway/leader-relay.md):

- "`OnlyLeadersServe`: A waiting replica never answers a request, directly or
  as a relay target."
- "`Only4010OnDrain`: 4010 means "this leader is draining". A leader that
  loses the lease, and a relay whose target went away, close plainly, and the
  client reconnects to the same address."
- "`Lose`: The leader exits 75 when its term ends".

## Observations and assumptions

- The stories run on the eval world's replica pair (`gateway.pair()`): two
  replicas on one Postgres, each reached by its own person client
  (`person.client({ replica })`). A replica's role, lease epoch and whether
  it answers `/health` are read from `pair.replicas`.
- A leader "dies" by SIGKILL and "freezes" by SIGSTOP (`world.faults.pause`);
  a frozen leader's later exit 75 is a planned stop.
- A cut-off turn is a mock Codex turn that pauses for 15 s. The mock keeps a
  queued turn until it is played to its end, so the next leader's agent plays
  the same turn again; the check is that it was asked again, told the message
  was resent, and that the turn completes marked retried.
- A chat is readable on the next leader within 20 s of the takeover.

## Requirements

- **LEAD-001**: When the leader dies, the other replica leads at a higher epoch, every chat made before is readable on it, and a turn the dead leader was running is sent to the agent again, says it was resent, and completes marked retried.
  Required scenarios: killed-leader-turn-carried-on, kills-mid-save-leave-every-chat-readable
  Tier: pr
- **LEAD-002**: A leader frozen while another replica takes the lead writes nothing into the records once it wakes, and stops itself; the new leader carries the frozen leader's turn on and keeps serving.
  Required scenarios: paused-leader-late-writes-dropped
  Tier: pr
- **LEAD-003**: A standby replica serves a person by relaying to the leader and does not lead itself; when the leader dies, the relayed socket closes without 4010, and when a leader drains on purpose, it closes with 4010 and the other replica takes the lead.
  Required scenarios: standby-relays-and-drain-says-so
  Tier: pr

## Plan

- [x] `eval` `verification/eval/enterprise/stories/pair-leader-*.ts` replace
  the stress pair steps `leaderKill`, `leaderKillMidSave`, `leaderZombie` and
  `leaderRelay`, which are deleted with receipts in
  `verification/eval/enterprise/replaced.json`.

## Verification

- `verification/eval/enterprise/stories/pair-leader-kill.ts`
- `verification/eval/enterprise/stories/pair-leader-kill-mid-save.ts`
- `verification/eval/enterprise/stories/pair-leader-zombie.ts`
- `verification/eval/enterprise/stories/pair-leader-relay.ts`
- Model: `docs/state/tla/services/gateway/DeploymentLeader.tla`, and the
  relay model behind `leader-relay.md`.
