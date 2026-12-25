import assert from "node:assert/strict"
import test from "node:test"
import { mcpClientNameFailures, namesMcpClient } from "./mcp-client-names.mjs"

const CALLER = "crates/nessa-conversation/src/mcp_servers/infrastructure/relay.rs"
const USES = [
  "use nessa_mcp_client::McpServers;",
  "use nessa_mcp_client as client;",
  "use {nessa_mcp_client as client, serde::Serialize};",
  "fn open(client: &nessa_mcp_client::McpServers) {}",
  `const Q: &CStr = cr"\\";\nuse nessa_mcp_client::McpServers;\nconst R: &str = "";`,
  `const Q: char = '"';\nuse nessa_mcp_client::McpServers;\nconst R: char = '"';`,
  'const Q: &str = r"\\";\nuse nessa_mcp_client::McpServers;\nconst R: &str = "";',
]

test("[MCPPORT-009|test|only-composition] only the SDK's front names the MCP client", () => {
  for (const source of USES) {
    assert.equal(namesMcpClient(CALLER, source), true, source)
    assert.equal(namesMcpClient("src-tauri/src/lib.rs", source), true, source)
    for (const allowed of ["nessa-mcp-client", "nessa-sdk"])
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
    "use nessa_agent_ports::agent_execution::mcp_servers::McpSessionCalls;",
    "//! nessa_mcp_client keeps the sessions\n",
    'const FILTER: &str = "nessa_mcp_client=info";',
    "use crate::infrastructure::mcp::serve;",
  ])
    assert.equal(namesMcpClient(CALLER, source), false, source)
})
