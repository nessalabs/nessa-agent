import assert from "node:assert/strict"
import test from "node:test"
import { agentProgramViolations } from "./agent-programs.mjs"

const gateway =
  "crates/nessa-gateway-machines/src/agents/infrastructure/launched_provider.rs"

test("spec_program_002 adapter-not-named: naming the adapter is refused", () => {
  for (const source of [
    "use nessa_acp::vendors::bind;",
    "use nessa_acp as programs;",
    "use {nessa_acp::vendors, std::sync::Arc};",
    `fn f(x: &'static str, q: char) { if q == '"' { g("https://a", nessa_acp::vendors::bind()) } }`,
  ])
    for (const path of [gateway, "crates/nessa-server/src/composition/agent.rs"])
      assert.equal(agentProgramViolations(path, source).length, 1, source)
})

test("spec_program_002 adapter-not-named: ports, prose and the front are left alone", () => {
  for (const [path, source] of [
    [gateway, "use nessa_agent_ports::agent_execution::providers::AgentProgram;"],
    [gateway, "fn f(x: &'static str) {}\n// was nessa_acp::vendors"],
    [gateway, "// nessa_acp::vendors speaks ACP\nuse std::sync::Arc;"],
    [gateway, 'const LEVELS: &str = "nessa_acp=warn";'],
    ["crates/nessa-sdk/src/lib.rs", "pub use nessa_acp::vendors;"],
    ["crates/nessa-gateway-machines/tests/agents/kiro.rs", "use nessa_acp::vendors;"],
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
