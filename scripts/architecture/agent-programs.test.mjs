import assert from "node:assert/strict"
import test from "node:test"
import { agentProgramViolations } from "./agent-programs.mjs"

const gateway = "crates/nessa-gateway/src/agents/infrastructure/launched_provider.rs"

test("spec_program_002 adapter-not-named: naming the adapter, or a module that holds it, is refused", () => {
  for (const source of [
    "use nessa_acp::vendors::bind;",
    "use nessa_sdk::infrastructure::acp::vendors::{bind, BindingRequest};",
    "use nessa_sdk::{\n    application::Agent,\n    infrastructure::{\n        acp::sessions::StdioMcpServer,\n        mcp::McpServers,\n    },\n};",
    "let started = nessa_sdk::infrastructure::harness_process::SupervisedHarness::spawn();",
    "use nessa_sdk::infrastructure;\nlet bound = infrastructure::acp::vendors::bind(agent, request);",
    "use nessa_sdk::infrastructure::{self, mcp};",
    "use nessa_sdk::infrastructure::*;",
    "use nessa_sdk::infrastructure as adapters;",
    "use nessa_sdk::{application::Agent, infrastructure};",
    "use nessa_sdk::{infrastructure, application::Agent};",
    "use nessa_sdk as sdk;",
    "use nessa_sdk::*;",
    "use nessa_acp as programs;",
    "use nessa_sdk::infrastructure::workspace_paths::FilesystemPaths;",
  ])
    assert.equal(agentProgramViolations(gateway, source).length, 1, source)
})

test("spec_program_002 adapter-not-named: ports, prose and composition are left alone", () => {
  for (const [path, source] of [
    [gateway, "use nessa_sdk::application::agent_execution::providers::AgentProgram;"],
    [gateway, "use nessa_sdk::infrastructure::{clock::RuntimeClock, mcp::McpServers};"],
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
