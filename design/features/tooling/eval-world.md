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

## Plan

- [x] `contract` The eval suite contract, census and layout (E0).
- [x] `world` A local world that owns its processes by the Eval world rules, with unit tests that break each rule.
- [x] `fail-closed` Not reached is green only for a capability not built: tier floors (`requires`), PR-tier reach that selects every area for a change it cannot place, deletion receipts (`replaced.json`), and the step gate read from the mock-agents pin.
- [ ] `sim-clock` The `sim-clock` feature on `nessa_timer` (E3).
