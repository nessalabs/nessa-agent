# Feature: The MCP client stands alone

## User intent

Saurav, 2026-12-23, on the client and server SDKs: "the goal is to maximally
cover this decrease our build times and blat raidus for any change use DDD to
properly seperate concers and build hexagoanl design and dependency inversions
and such so we can maximally test everything as well".

`nessa-conversation`, `nessa-gateway`, `nessa-mcp-authorization` and
`nessa-github-provider` name the MCP client's own types today, so an edit to how
Nessa talks to an MCP server compiles nearly all of Nessa again, and none of
them can be tested without the client. After this they name ports, only
`nessa-server` names the client, and the client can be replaced by a fake.

What a session does over time doesn't change. Its state page and model are
[Conversation grants and upstream sessions](../../../docs/state/services/mcp/sessions.md),
and its ordering tables are in
[MCP connections](../../../docs/design/mcp-connections.md).

## Requirements

- **MCPPORT-001**: A caller sees the same answers through the port from the fake, from a server on stdio and from one on HTTP: the server's tools, a call's result, and the server's own error.
  Required scenarios: lists-and-calls, server-error
- **MCPPORT-002**: A call the server is too slow to answer ends as timed out, the server is told that it was cancelled, and the session answers the next call.
  Required scenarios: slow-server
- **MCPPORT-003**: A server that goes away during a call ends that call as a failure, never as an answer. Over HTTP, where the request may have been carried out, the failure says that it is not known.
  Required scenarios: closed-mid-call
- **MCPPORT-004**: An answer larger than its bound, or one that isn't MCP, is refused as what it is.
  Required scenarios: oversized, malformed
- **MCPPORT-005**: A server that refuses a call as unauthorized is asked once more with the bearer its authorization owner gives in return. Without one, the call ends as unauthorized. Calls run together, so a refusal can come late: when the refused bearer is no longer the current one, the owner gives the current one and doesn't refresh it.
  Required scenarios: unauthorized-then-authorized, still-unauthorized, late-refusal
- **MCPPORT-006**: A caller that stops waiting for a call leaves nothing of it running: the server is told, and nothing of the call is kept.
  Required scenarios: cancelled-call
- **MCPPORT-007** [model]: No session is open under a revoked grant, whichever client opened it.
  Model rules: mcp-sessions#NoOpenAfterRevoke
- **MCPPORT-010**: The call gate of a session's owner is asked before each request, whichever client opened the session. A refused request doesn't reach the server.
  Required scenarios: gated-calls
- **MCPPORT-008**: Revoking a grant ends every session registered under it, once. One that registers afterwards is refused.
  Required scenarios: revoked-with-sessions, revoked-before-registering
- **MCPPORT-009**: Outside tests, no crate but the SDK's front names the MCP client as a dependency or in its source.
  Required scenarios: only-composition
- **MCPPORT-011** [test]: A call whose work crashes inside Nessa is answered with an error that says so, whether a tool of Nessa's own ran it or it was passed on to a server. Its ID is free again, and the other calls go on.
  Required scenarios: a-call-that-crashes-is-answered-with-an-error-and-its-id-is-free-again, a-forwarded-call-that-crashes-is-answered-with-an-error-and-its-id-is-free-again
- **MCPPORT-012** [test]: Nessa's shell server waits a minute for its caller to read an answer before it takes the caller for gone. The host's stop is heard during that wait, ends the command that runs, and is recorded as the host's.
  Required scenarios: a-large-answer-that-is-read-late-leaves-the-tool-running, a-host-that-stops-the-tool-is-heard-while-an-answer-is-not-read

## Plan

- The values that cross the border and the ports sit in `nessa-agent-ports`
  under `agent_execution::mcp_servers`, beside what the ACP binding and the
  client already share there.
- The ports are small, one per kind of caller: `McpConfigured` (what is
  configured), `McpServerSet` (replacing it), `McpOpener` (open a session under a
  grant), `McpOnceOpener` (open one outside any), `McpDeclaredUis` (what a listed
  tool's UI is), `McpSessionCalls` (an app's calls on a conversation's own
  session), `McpOverStreams` (a session on a program the
  caller started) and `OpenMcpSession` (one open session). `McpServers` and
  `McpSession` in `nessa-mcp-client` implement them.
- A grant belongs to `McpOwner`, not to the client: it keeps the sessions
  registered under it and ends them when it is revoked. That needs no client.
- What our own MCP servers say (which protocol revision to answer with, and the
  skills methods) is in `nessa-mcp-protocol`, which is pure. They are servers and
  don't need a client for it.
- `nessa-conversation` builds the client only for its `test-support` fixtures, so
  an edit to the client doesn't rebuild it or `nessa-gateway` outside tests.
- The bearer a remote server gets is given by the authorization owner through
  `RemoteAuthorization`. The adapters that join the two are in `nessa-server`.

## Adversarial review

See the pull request until the first review is done.
