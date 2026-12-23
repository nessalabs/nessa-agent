import assert from "node:assert/strict"
import test from "node:test"
import { engineRunnerNameFailures, namesEngineRunner } from "./engine-runner-names.mjs"

const ADAPTER = "crates/nessa-acp/src/executions/worker.rs"
const USES = [
  "use nessa_agent_ports::runner::AttachmentTransition;",
  "use nessa_agent_domain::runner;",
  "use nessa_agent_ports::{clock, runner::turn_resumption};",
  "pub use nessa_agent_ports::*;",
  "use nessa_agent_ports as ports;",
  "fn f() { nessa_agent_ports::runner::checked_load(load, id); }",
]

test("only the engine and tests name what states that the engine did something", () => {
  for (const source of USES) {
    assert.equal(namesEngineRunner(ADAPTER, source), true, source)
    assert.equal(namesEngineRunner("crates/nessa-sdk/src/lib.rs", source), true, source)
    assert.equal(namesEngineRunner(ADAPTER, source, true), false, source)
    for (const allowed of [
      "crates/nessa-agent-engine/src/agent_execution/agents/agent.rs",
      "crates/nessa-acp/tests/acp/contracts/support.rs",
    ])
      assert.equal(namesEngineRunner(allowed, source), false, source)
  }
  for (const source of [
    "use nessa_agent_ports::agent_execution::providers::AgentProvider;",
    "use nessa_agent_ports::{clock::Clock, dto};",
    "use nessa_protocol::sandbox_runner::EgressPolicy;",
    "// nessa_agent_ports::runner",
  ])
    assert.equal(namesEngineRunner(ADAPTER, source), false, source)
  assert.match(engineRunnerNameFailures([ADAPTER])[0], /^crates\/nessa-acp\/src/)
})
