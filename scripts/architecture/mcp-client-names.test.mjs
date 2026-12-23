import assert from "node:assert/strict"
import test from "node:test"
import { mcpClientNameFailures, namesMcpClient } from "./mcp-client-names.mjs"

const CALLER = "crates/nessa-conversation/src/mcp_servers/infrastructure/relay.rs"
const USES = [
  "use nessa_mcp_client::McpServers;",
  "use nessa_sdk::infrastructure::mcp::McpServers;",
  "use nessa_sdk::infrastructure::{\n    acp::sessions::McpServerProblem,\n    mcp::McpServers,\n};",
  "use nessa_sdk::{domain::common, infrastructure::{clock::Clock, mcp}};",
  "fn open(client: &nessa_sdk::infrastructure::mcp::McpServers) {}",
  "use nessa_sdk::infrastructure as sdk;\nfn f(_: sdk::mcp::McpServers) {}",
  "use nessa_sdk::infrastructure;\nfn f(_: infrastructure::mcp::McpServers) {}",
  "use nessa_sdk::infrastructure::{self as sdk, clock};",
  "use nessa_sdk::infrastructure::*;",
  "use nessa_sdk::{domain::common, infrastructure};",
  "use nessa_sdk as sdk;",
  "use ::nessa_sdk as sdk;",
  "use {nessa_sdk as sdk, serde::Serialize};",
  "use nessa_sdk::{self, domain::common};",
  `const Q: &CStr = cr"\\";\nuse nessa_sdk::infrastructure::mcp::McpServers;\nconst R: &str = "";`,
  "use nessa_sdk::*;",
  `const Q: char = '"';\nuse nessa_sdk::infrastructure::mcp::McpServers;\nconst R: char = '"';`,
  'const Q: &str = r"\\";\nuse nessa_sdk::infrastructure::mcp::McpServers;\nconst R: &str = "";',
]

test("[MCPPORT-009|test|only-composition] only the SDK's front and the composition name the MCP client", () => {
  for (const source of USES) {
    assert.equal(namesMcpClient(CALLER, source), true, source)
    assert.equal(namesMcpClient("src-tauri/src/lib.rs", source), true, source)
    for (const allowed of ["nessa-mcp-client", "nessa-sdk", "nessa-server"])
      assert.equal(namesMcpClient(`crates/${allowed}/src/lib.rs`, source), false)
    assert.equal(namesMcpClient(CALLER, source, true), false)
    assert.equal(
      namesMcpClient("crates/nessa-conversation/tests/mcp_servers/mod.rs", source),
      false,
    )
  }
  assert.match(mcpClientNameFailures([CALLER])[0], /relay\.rs: names the MCP client/)
})

test("a port, a comment, a log filter and a crate's own module are not the client", () => {
  for (const source of [
    "use nessa_sdk::application::agent_execution::mcp_servers::McpSessionCalls;",
    "use nessa_sdk::infrastructure::{acp::sessions::mcp_problem, clock::Clock};",
    "use nessa_sdk::infrastructure::{acp::{sessions::mcp, vendors}, clock};",
    "use nessa_sdk::{infrastructure::clock::Clock, domain::common};",
    "use nessa_sdk::{application::{self as app}, domain::D};",
    "use nessa_sdk::{domain::common::{self as c, X}, application::A};",
    "use nessa_sdk::{infrastructure::acp::{self as acp, mcp_problem}};",
    "use nessa_sdk::domain::*;",
    "//! nessa_sdk::infrastructure::mcp keeps the sessions\n",
    'const FILTER: &str = "nessa_mcp_client=info";',
    "use crate::infrastructure::mcp::serve;",
  ])
    assert.equal(namesMcpClient(CALLER, source), false, source)
})
