import assert from "node:assert/strict"
import test from "node:test"
import { agentProgramViolations } from "./agent-programs.mjs"

const gateway = "crates/nessa-gateway/src/agents/infrastructure/launched_provider.rs"

test("spec_program_002 adapter-not-named: every way to name the adapter is refused", () => {
  for (const source of [
    "use nessa_acp::vendors::bind;",
    "use nessa_sdk::infrastructure::acp::vendors::{bind, BindingRequest};",
    "use nessa_sdk::{\n    application::Agent,\n    infrastructure::{\n        acp::sessions::StdioMcpServer,\n        mcp::McpServers,\n    },\n};",
    "let started = nessa_sdk::infrastructure::harness_process::SupervisedHarness::spawn();",
  ])
    assert.equal(agentProgramViolations(gateway, source).length, 1, source)
})

test("spec_program_002 adapter-not-named: ports, prose and composition are left alone", () => {
  for (const [path, source] of [
    [gateway, "use nessa_sdk::application::agent_execution::providers::AgentProgram;"],
    [gateway, "// nessa_acp::vendors speaks ACP\nuse std::sync::Arc;"],
    [gateway, 'const LEVELS: &str = "nessa_acp=warn";'],
    [
      "crates/nessa-server/src/composition/agent.rs",
      "use nessa_sdk::infrastructure::acp;",
    ],
    ["crates/nessa-gateway/tests/agents/kiro.rs", "use nessa_sdk::infrastructure::acp;"],
  ])
    assert.deepEqual(agentProgramViolations(path, source), [], source)
})
