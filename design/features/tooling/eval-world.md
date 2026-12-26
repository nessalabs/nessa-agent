# Evaluation suite world and clock

## User intent

Saurav asked for one evaluation suite for Nessa with a clean, reusable API,
mock time with jitter and chaos, and fewer, well-formed tests (project thread,
2026-12-07). A check is only worth its run when the world it ran on was whole
and nothing it started outlived it, and when a sim clock never wakes a sleeper
early or strands one. The contract is
[docs/design/eval-suite.md](../../../docs/design/eval-suite.md); the state
pages [Eval world](../../../docs/state/services/tooling/eval-world.md) and
[Sim clock](../../../docs/state/services/tooling/sim-clock.md) own the charts
and the TLA+ models.

## Requirements

- **EVALWORLD-001**: A check runs only on a whole world: the world starts every process it needs before the check, and the run fails when anything it started is still running at the end.
  Required scenarios: gateway-health-read
  Tier: pr
- **EVALWORLD-002** [model]: In the model of every start, kill, crash, hung stop and escape, dependents stop first, a check starts only on a whole world, an unplanned crash or a leak fails the run, and nothing is left running.
  Model rules: tooling-eval-world#StopsDependentsFirst, tooling-eval-world#CheckOnlyOnAWholeWorld, tooling-eval-world#CrashFails, tooling-eval-world#LeakFails, tooling-eval-world#NothingLeftRunning
- **EVALWORLD-003** [model]: In the model of warps delivered late and out of order, no sleeper wakes before its deadline, no process's view of time goes back, an interval never bursts, and a due sleeper is never stuck waiting for real time.
  Model rules: tooling-sim-clock#WakeNeverEarly, tooling-sim-clock#ViewNeverBack, tooling-sim-clock#NoBurst, tooling-sim-clock#DueSleeperNeverStuck
- **EVALWORLD-004**: In a process built with the sim clock, a monotonic warp moves `now()` and every sleep, timeout and interval taken through `nessa_timer::clock` forward: a sleep whose deadline the warp passed ends without waiting for real time, none ends before its deadline, an interval's next tick lies after the warped view, and `wall_now()` does not move. With no warp, the sim clock reads and waits as the real one does.
  Required scenarios: warp-ends-passed-sleep, warp-leaves-later-sleep, warp-ends-timeout, interval-skips-warped-ticks, no-warp-is-real-time
  Tier: pr
- **EVALWORLD-005**: A wall warp moves `wall_now()` and the monotonic clock by the same amount, and neither ever goes back.
  Required scenarios: wall-warp-moves-both
  Tier: pr
- **EVALWORLD-006**: Jitter only lengthens a wait: with jitter set, each sleep, timeout and interval tick through the sim clock ends at or after its deadline and no more than the jitter bound after it, and the same seed draws the same stretches in the same order.
  Required scenarios: jitter-never-early, jitter-same-seed-same-stretches
  Tier: pr
- **EVALWORLD-007**: The world's warp returns only once every participant that acknowledges has applied it, a restarted participant counts as up only once it applied every warp so far, and a process that does not acknowledge with the pid the world started and the features it needs ends the start as "could not start".
  Required scenarios: warp-wakes-fixture-sleeper, restarted-fixture-catches-up, eval-feature-missing-could-not-start, warp-during-start-waits-for-starter
  Tier: nightly
- **EVALWORLD-008** [model]: In the model of warps of both kinds delivered late and out of order, to participants that acknowledge and ones that do not, with restarts, no view goes back while a participant is up, a monotonic warp leaves the wall clock, a wall warp moves both, the world's warp returns only after every acknowledging participant applied it, and a restarted one counts as up only once it caught up.
  Model rules: tooling-sim-clock-control#MonoNeverBack, tooling-sim-clock-control#WallNeverBack, tooling-sim-clock-control#MonotonicLeavesWall, tooling-sim-clock-control#WallWarpMovesBoth, tooling-sim-clock-control#WarpReturnsAfterApplied, tooling-sim-clock-control#ReadyHasApplied, tooling-sim-clock-control#NoViewAhead, tooling-sim-clock-control#WallNeverAheadOfMono, tooling-sim-clock-control#WaitingCanReturn
- **EVALWORLD-009**: With the slow store set, each statement a `nessa_data` transaction runs waits a seeded delay no longer than its bound before it runs, and once cleared no statement waits.
  Required scenarios: slow-store-delays-statements, slow-store-cleared
  Tier: pr
- **EVALWORLD-010**: A runtime fault flag turns off its guard only in the eval binary and only while the world has it set; a flag the binary does not know is refused, and the world's `flags.set` fails naming it. No release build can carry a flag. The first flag, `store-fence-off`, lets a deposed `nessa_data` writer write, which the fence check catches.
  Required scenarios: fence-flag-lets-deposed-write, unknown-flag-refused, no-flag-without-eval-build
  Tier: pr
- **EVALWORLD-011**: A client reaches the gateway through the world's fault proxy: stalled, it holds every byte both ways; dropped, it closes every connection and refuses new ones; healed, it forwards what it held, in order; delayed, each chunk waits and order is kept. Record readers never go through it.
  Required scenarios: stall-then-heal-delivers-in-order, drop-refuses-until-heal, delay-keeps-order, upstream-close-delivers-held
  Tier: pr
- **EVALWORLD-012** [model]: In the model of the proxy's modes and reconnects, no byte is lost or repeated on an open connection, none is delivered while stalled or after a drop, a dropped proxy has no open connection, and a healed proxy can always forward what it holds.
  Model rules: tooling-fault-proxy#InOrderNoLossNoDuplicate, tooling-fault-proxy#NothingWhileStalled, tooling-fault-proxy#NothingAfterDrop, tooling-fault-proxy#DroppedRefusesConnections, tooling-fault-proxy#HealedBytesFlow
- **EVALWORLD-013**: Every call to the canary MCP server appears once in `effects.jsonl`, in the order the calls arrived, and every file under the watched folder whose content changed between two observations appears once for that change, with sequence numbers from the one process that writes the file.
  Required scenarios: canary-call-logged, sentinel-change-logged
  Tier: pr
- **EVALWORLD-014**: A bridged window's clock follows the world's warps: each warp fast-forwards every bridged page by its amount after the gateway applied it, and a page bridged later first catches up with every warp before it.
  Required scenarios: bridged-page-follows-warp, late-bridge-catches-up
  Tier: pr
- **EVALWORLD-015**: A world gets a warp only when every crate its gateway links reads time through `nessa_timer::clock`, or is bound: it reads a time no warp can move (a database's clock, a peer's certificate check) only in code that the capabilities it names as reaching it run. A world that needs a warp that bound crate's time breaks, beside a capability that reaches it, is "not reached", naming the crate.
  Required scenarios: warp-refused-where-a-bound-crate-runs
  Tier: pr
- **EVALWORLD-016** [model]: In the model of two or three replicas, at most one leads, a leader's link to the store is open, cutting that link drops the lead, the check starts only once every replica is up and one leads, a death during start is "could not start" rather than a crash, a replica that stops itself after the cut is not a crash, and an unplanned crash fails the finished run.
  Model rules: tooling-eval-pair#OneLeader, tooling-eval-pair#LeaderSeesTheStore, tooling-eval-pair#PartitionDropsTheLead, tooling-eval-pair#CheckOnlyOnAWholePair, tooling-eval-pair#StartDeathIsCouldNotStart, tooling-eval-pair#DeposedStopIsPlanned, tooling-eval-pair#UnplannedCrashFails, tooling-eval-pair#CouldNotStartIsNotACrash, tooling-eval-pair#NoDeadEnd
- **EVALWORLD-017**: Two replicas share one Postgres and one of them leads before the check starts. A store link adds no delay of its own (it turns off Nagle on both sides, so a request written in parts does not wait on a delayed acknowledgement). Killing a replica's store link closes that link; a partition that leaves it open fails the check. The cut replica's later exit 75 is a planned stop, and so is that of a replica the world paused (SIGSTOP) once it resumes; an exit 75 while its link is still open and it was never paused fails the run, and stopping or killing a paused replica wakes it so it takes the signal itself, and the replica whose link is open becomes the leader. A death during start is "could not start".
  Required scenarios: link-cut-drops-the-connection, link-adds-no-delay, deposed-exit-is-planned, paused-lease-exit-is-planned, a-paused-process-is-woken-to-stop, death-during-start-could-not-start, one-leader, partition-moves-the-lead, partition-is-a-split
  Tier: pr
- **EVALWORLD-018**: A Postgres URL, the gateway, the fake KMS, openssl and psql make `world.postgres`, `world.pair` and `fault.partition` present, and the gateway those worlds start keeps its stores in that database. Without any one of them the three stay absent and a check that needs them is not reached. A core test that prepares a pair follows that absence for the gateway, the fake KMS and openssl, and supplies its own URL. The job that runs those tests builds the gateway binary and the fake key service first, and that runner has openssl, so the tests run; they skip only when one of those is still absent.
  Required scenarios: postgres-url-makes-them-present, prepare-follows-absence, postgres-gateway-healthy
  Tier: pr

## Plan

- [x] `contract` The eval suite contract, census and layout (E0).
- [x] `world` A local world that owns its processes by the Eval world rules, with unit tests that break each rule.
- [x] `fail-closed` Not reached is green only for a capability not built: tier floors (`requires`), PR-tier reach that selects every area for a change it cannot place, deletion receipts (`replaced.json`), and the step gate read from the mock-agents pin.
- [x] `sim-clock` The `sim-clock` feature on `nessa_timer` (E3): sim `Sleep`, `Timeout`, `Interval`, `Elapsed` and `wall_now` behind the same names, warps and jitter (EVALWORLD-004..006).
- [x] `control` `nessa-eval-control`, the one reader of the control folder in a Rust process: clock lines, `faults.json`, acknowledgements in `seen/` (EVALWORLD-007, 008).
- [x] `slow-store` Seeded statement delay in `nessa_data` (EVALWORLD-009).
- [x] `flags` Runtime fault flags and the first one, `store-fence-off` (EVALWORLD-010).
- [x] `binary` The `eval` feature on `nessa-server`, built into `target/eval-binary` with its own cache key; build cost measured (EVALWORLD-007).
- [x] `proxy` The fault proxy in the eval core, people's requests through it when a world needs `fault.proxy` (EVALWORLD-011, 012).
- [x] `canary` The canary in the runner's process: MCP server and filesystem sentinel, one writer of `effects.jsonl` (EVALWORLD-013).
- [x] `window-clock` `ClockHandle.bridge` (EVALWORLD-014).
- [x] `pair` Two replicas on one Postgres, one leader, a store link per replica, and a partition that drops the cut replica's lead (EVALWORLD-016, 017, 018).
