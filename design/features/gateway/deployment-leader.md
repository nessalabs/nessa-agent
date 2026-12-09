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
  (`person.client({ replica })`). Who holds the lease, and at what epoch, is
  read from the deployment's own lease row (`deployment.lease`, the
  `deployment_lease` table the product fences by). What each replica says it
  is (its leader, standby or stop lines) and whether it answers `/health` are
  read from `pair.replicas`. A replica leads when the lease row names it, it
  says it leads, and it answers.
- A leader "dies" by SIGKILL and "freezes" by SIGSTOP (`world.faults.pause`).
  A pause stands for a lost lease: the world refuses to resume a paused
  replica until the lease row has moved past the epoch it held, and its later
  exit 75, read from the world's own exit record (`world.faults.exited`), is a
  planned stop.
- A cut-off turn is a mock Codex turn that pauses for 15 s. The mock takes a
  queued turn for the first prompt that reaches it, so the next leader's
  agent plays its default turn for the prompt sent again; the check is that
  it was asked again, told it was cut off while it was working (the dead
  leader had already handed it over), and that the turn completes marked
  retried.
- Saves are in flight when a leader dies: each chat streams 160 text parts
  25 ms apart, which the gateway saves every 100 ms, so saves are in flight
  for about 4 s, and the kill lands once the last chat's agent was handed its
  prompt. After the takeover every chat ends completed, and the last one is
  marked retried.
- A chat is readable on the next leader once it holds the lease; the check
  waits under the area's deadline, with no bound of its own.
- A late write is owed: the frozen leader was running a turn when it froze.
  The check does not see the late write being refused; it sees that the
  records are exactly what the successor wrote after the old leader woke and
  exited.
- A standby that relays is told apart from one that serves by the lease: the
  relayed turn completes while the lease row still names the leader at the
  same epoch, and the leader's own records hold it.
- The old `leaderZombie` step also failed when the next leader's log said its
  MCP servers were off. That is not a leader rule, and no story here carries
  it.

## Requirements

- **LEAD-001**: When the leader dies, the other replica takes the lease at a higher epoch, every chat made before, even one cut mid-save, is readable on it, and a turn the dead leader was running is sent to the agent again, says it was cut off mid-work, and completes marked retried.
  Required scenarios: killed-leader-turn-carried-on, kills-mid-save-leave-every-chat-readable
  Tier: pr
- **LEAD-002**: A leader frozen while another replica takes the lead writes nothing into the records once it wakes, and stops itself with exit 75 after saying it lost the lease; the new leader carries the frozen leader's turn on and keeps serving.
  Required scenarios: paused-leader-late-writes-dropped
  Tier: pr
- **LEAD-003**: A standby replica serves a person by relaying to the leader, which keeps the lease and stores the turn, and does not lead itself; when the leader dies, the relayed socket closes without 4010, and when a leader drains on purpose, it closes with 4010 and the other replica takes the lead.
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
