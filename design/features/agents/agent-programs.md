# Agent programs behind ports

## User intent

Saurav (2026-12-23, SDK build): separate the concerns so that a change touches
little, builds stay fast, and everything can be tested as much as possible.

An agent program is Claude, Codex, OpenCode and so on, run as a process that
speaks ACP. `nessa-acp` is the adapter that speaks it. Before this, the gateway
and the conversations reached into that adapter, so an edit to one agent program
rebuilt both.

Sources:

- [One descriptor per coding agent](agent-descriptors.md) owns what an agent is
  and where its own code lives.
- [Shared port tests](../../../docs/design/port-tests.md) says how one set of
  tests runs on a fake and on the real thing.
- Issue: https://github.com/nessalabs/nessa-agent/issues/2634

```mermaid
flowchart LR
  server["nessa-server puts it together"] --> gateway["nessa-gateway"]
  server --> acp["nessa-acp"]
  gateway -- "asks AgentProgram to bind" --> ports["ports in the engine"]
  gateway -- "asks LocalPrograms to start" --> own["the gateway's own port"]
  acp -- "implements AgentProgram" --> ports
```

## Decisions

- The gateway decides when a start may happen and with which credential. The
  adapter decides how the program is run. `AgentProgram` is the line between
  them: the gateway gives it the credentials of this start and who admits it,
  and gets a program ready to open sessions.
- The gateway's issue providers and team chat start programs that are no agent.
  They ask a port of the gateway, `LocalPrograms`. nessa-server answers it with
  the process scope that agent programs run in.
- Where an agent keeps its own login is the agent program's knowledge. nessa-server
  looks it up and gives the gateway an environment that is ready to ask in.
- Which of Claude's own settings a launch passes on is a value both sides read,
  so it is with the launch facts in `nessa-agent-launch`.

## Observations and assumptions

- `nessa-sdk` still re-exports the adapter to the gateway and the conversations.
  An edit to `nessa-acp` stops rebuilding them when they name the crates they use
  instead of `nessa-sdk`, which is step 3 of piece S in issue 2634.
- Nothing here changes over time: a program is bound, and the provider it gives
  owns the session. The [agent accounts page](../../../docs/state/services/gateway/agent-accounts.md)
  owns the order of admission and start.

## Requirements

- **PROGRAM-001**: Every start of an agent that Nessa keeps a credential for is bound with the credential read for that start, and asks the gateway's gate before each local process. Everything else stays as composed. A program for another agent than the launch is refused.
  Required scenarios: bound-with-this-start, each-start-reads-again, another-agent-refused
- **PROGRAM-002**: No shipped source of the gateway or the conversations names the ACP adapter. What they need from it they ask of a port, or read as a value.
  Required scenarios: adapter-not-named
- **PROGRAM-003**: An agent program is one module of the adapter and one line in its list. Shared adapter code names no program.
  Required scenarios: one-line-each, shared-code-names-no-program
- **PROGRAM-004**: Every agent program keeps one contract: turns are answered in order under their own id, a refused handoff sends nothing, one turn runs at a time, a turn dropped or closed before its files were ready was never sent and leaves nothing behind, cancelling a turn leaves the session running, a close ends the running turn as cancelled and says so when a failure or a deadline was the reason, a second close says what the first said, a failure no one heard of is told to the next turn once, a session no one holds or reads ends its agent, a closed session takes another turn and comes back under its id, and an agent that dies, answers something unreadable or loses its answer is cleaned up and never reported as finished. The stand-in keeps the same contract as the real programs.
  Required scenarios: every-program, a-catalog-agent, stand-in
- **PROGRAM-005**: The adapter says where an agent's own login lives for exactly the agents whose descriptor says they run on one.
  Required scenarios: own-logins-match-descriptors
- **PROGRAM-006**: A program the gateway starts gets exactly the arguments, folder and variables it was given and none of the gateway's own, its cleanup says the same thing twice, and a program that is not there is refused. The stand-in keeps the same contract as the real one.
  Required scenarios: stand-in, supervised
- **PROGRAM-007**: A turn whose agent dies, answers something unreadable or loses its answer is saved as failed, with why and with what the agent had said, and is sent once. A turn whose agent goes silent ends as cancelled when the agent is closed.
  Required scenarios: broken-turns-settle, stalled-turn-ends-with-close

## Checks

| Rule | Check |
| --- | --- |
| PROGRAM-001 | `spec_program_001_bound_with_this_start` in `crates/nessa-acp/tests/acp/contracts/programs.rs`; the gateway's side is `spec_program_001_*` in `crates/nessa-gateway-machines/tests/agents/launched_provider.rs` |
| PROGRAM-002 | `scripts/architecture/agent-programs.test.mjs` |
| PROGRAM-003 | `scripts/architecture/agent-programs.test.mjs`; `spec_agent_001_registries_match_descriptors` holds the list to the descriptors |
| PROGRAM-004 | `agent_program_contract` in `crates/nessa-agent-engine/src/agent_execution/providers/contract_tests.rs`, run on the stand-in in `crates/nessa-agent-engine/tests/application/agent_execution/providers/stand_in.rs` and on every program in `crates/nessa-acp/tests/acp/contracts/programs.rs` |
| PROGRAM-005 | `spec_program_005_own_logins_match_descriptors` in `crates/nessa-acp/tests/acp/vendors.rs` |
| PROGRAM-006 | `local_programs_contract` in `crates/nessa-gateway/src/core/local_programs/contract_tests.rs`, run on the stand-in there and on the real one in `crates/nessa-server/src/infrastructure/local_programs.rs` |
| PROGRAM-007 | `spec_program_007_*` in `crates/nessa-agent-engine/tests/application/agent_execution/providers/stand_in.rs` |

Claude, Codex, OpenCode and Kiro each run a whole conversation in the evaluation
suite's `provider-conversation-lifecycle` story (TURN-001).
