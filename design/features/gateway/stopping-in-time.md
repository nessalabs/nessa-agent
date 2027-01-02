# Feature: The gateway stops within its time

## User intent

Saurav, 2027-01-02, about what the audit of Nessa's threads found: "alright lets batch
these things in related issues". Stopping the gateway had no limit for the whole. macOS and Linux
end it after 30 seconds, so an answer could be cut off before its agent was told to stop, and a
restart for a changed setting, which nobody ends from outside, could wait for good.
Issue: [#3519](https://github.com/nessalabs/nessa-agent/issues/3519).

## Requirements

- **GWSTOP-001**: From the moment the gateway is asked to stop its process is gone within 29 seconds: 20 for its cleanup, one for connections that are still open, three for blocking work and five for the last telemetry. A cleanup that did not finish is cut off, logged, and reported as not confirmed.
  Required scenarios: a-cleanup-that-hangs-is-cut-off, an-open-answer-does-not-hold-the-stop, the-parts-fit-before-the-system-ends-it
- **GWSTOP-002**: The stop of the agents begins at once, beside the reads that are still going on and not after them. It happens once. The chat store closes only after both, and only if the agents' stop worked.

## Plan

`crates/nessa-server/src/composition/stopping.rs` owns the limits of the cleanup and the connections, and its test adds the two
that come after. The steps and their report stay
where they were, in `root.rs` and `nessa-gateway-host`.

| While | Happens | Then |
| --- | --- | --- |
| serving | a stop is asked | no new connections, agents and reads both end |
| ending | everything ended | stopped, confirmed |
| ending | 20 seconds passed | the rest is cut off, stopped, not confirmed |
| cleaned up | a connection is still open after a second | cut off, stopped |

## Limits

- An agent whose chat is in the middle of being changed is told to stop after that change, or after
  ten seconds.
- GWSTOP-002 has no test of its own. It was checked by reading the order in `root.rs`.
- A restart the gateway asked for itself needs a confirmed stop. When the stop was cut off, the gateway
  ends with an error instead, and the system starts it again.
- 30 seconds is what `ExitTimeOut` (macOS) and `TimeoutStopSec` (Linux) give it. A change there
  needs a look here.

## Verification

- GWSTOP-001: `crates/nessa-server/tests/composition/stopping.rs`.
