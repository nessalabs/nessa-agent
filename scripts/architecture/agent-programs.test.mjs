import assert from "node:assert/strict"
import test from "node:test"
import { agentProgramViolations } from "./agent-programs.mjs"

const gateway =
  "crates/nessa-gateway-machines/src/agents/infrastructure/launched_provider.rs"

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
    "use nessa_sdk::{application::Agent, self as sdk};",
    "use ::nessa_sdk::{infrastructure::{clock::{Clock, RuntimeClock}, acp}};",
    `fn f(x: &'static str, q: char) { if q == '"' { g("https://a", nessa_acp::vendors::bind()) } }`,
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
    [gateway, "fn f(x: &'static str) {}\n// was nessa_acp::vendors"],
    [
      gateway,
      "let c = Parts { clock: nessa_sdk::infrastructure::clock::RuntimeClock::new(), workspace_paths: paths };",
    ],
    [
      gateway,
      "fn f(clock: &nessa_sdk::infrastructure::clock::RuntimeClock) { let acp = 1; }",
    ],
    [
      gateway,
      "use nessa_sdk::{infrastructure::mcp::{self, McpServers}, application::Agent};",
    ],
    [gateway, "// nessa_acp::vendors speaks ACP\nuse std::sync::Arc;"],
    [gateway, 'const LEVELS: &str = "nessa_acp=warn";'],
    [
      "crates/nessa-server/src/composition/agent.rs",
      "use nessa_sdk::infrastructure::acp;",
    ],
    [
      "crates/nessa-gateway-machines/tests/agents/kiro.rs",
      "use nessa_sdk::infrastructure::acp;",
    ],
  ])
    assert.deepEqual(agentProgramViolations(path, source), [], source)
})

test("spec_program_003 one-line-each: a program is its module and one line in the list", () => {
  const registry = "crates/nessa-acp/src/vendors/mod.rs"
  const modules =
    "pub mod claude;\npub mod codex;\npub mod discovery;\npub mod standard;\n"
  const lists = "const VENDORS: &[Vendor] = &[claude::VENDOR, codex::VENDOR];\n"
  assert.deepEqual(agentProgramViolations(registry, modules + lists), [])
  for (const source of [
    `${modules}${lists}fn limits() { codex::image_limits() }`,
    `${modules}const VENDORS: &[Vendor] = &[claude::VENDOR];`,
    `${modules}${lists}pub mod kiro { pub fn limits() {} }`,
    `${modules}const VENDORS: &[Vendor] = &[claude::VENDOR, Vendor { bind: bind::<codex::Codex> }];`,
  ])
    assert.equal(agentProgramViolations(registry, source).length, 1, source)
})

test("spec_program_003_shared_code_names_no_program", () => {
  const worker = "crates/nessa-acp/src/executions/worker.rs"
  for (const source of [
    "use crate::vendors::codex;",
    "use crate::{profile::AcpProfile, vendors::{claude::Claude}};",
    "fn f() { crate::vendors::kiro::login() }",
    "fn f(a: AgentId) -> bool { a == AgentId::CLAUDE }",
  ])
    assert.equal(agentProgramViolations(worker, source).length, 1, source)
  for (const source of [
    "// crate::vendors::codex",
    "use nessa_types::agents::vendors::descriptors;",
    "fn f() {}\n#[cfg(test)]\nmod tests { use crate::vendors::codex::Codex; }",
    "fn f(name: &str) { AgentId::parse(name); }",
  ])
    assert.deepEqual(agentProgramViolations(worker, source), [], source)
  assert.deepEqual(
    agentProgramViolations(
      "crates/nessa-acp/src/vendors/codex/mod.rs",
      "use crate::vendors::codex::tools;",
    ),
    [],
  )
})
