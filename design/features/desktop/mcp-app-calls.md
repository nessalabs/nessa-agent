# What an MCP App may ask of the gateway

## User intent

An MCP App that a tool call opened in a chat works with its own server only:
it reaches that server and calls that server's tools meant for apps, never
another server's. A message the app sends goes as the person's turn without
asking them only when the chat already runs with full access, or when the
person chose "Always allow this app" for its server.

Sources, each quoted where a rule below rests on it:

- [MCP App calls](../../../docs/design/mcp-app-calls.md): "an app reaches
  only its own server, and calls only that server's tools visible to apps";
  row M6c: "Cedar's `app.sendUnreviewed` permits it: the conversation's
  approval mode is `full` (`app.message_full_access`), or the person chose
  'Always allow this app' for the app's server"; row M7: "otherwise [...] a
  message offers Allow, Always allow this app, Deny".
- [ADR 344, MCP UI](../../../docs/adr/done/344-mcp-ui.md).
- MCP App calls, row "the tool is not listed, or its `visibility` excludes
  `app`": `Refused(mcp_tool_not_for_app)`.

## Observations and assumptions

- Whether the app is one at all, whether its server listed the tool and the
  size of its arguments are decided outside this policy (mcp-app-calls.md);
  these rules hold for the server, tool and mode the gateway hands Cedar.
- Three mutants change no answer, and the table pins them as the accepted
  survivors: dropping `app.other_server` or `app.other_server_tool` (no
  permit reaches another server's tool or another server anyway), and
  `app.own_server` without its condition (`app.other_server` still refuses
  every other server). Removing both halves of the reach rule at once would
  open every server; no single mutant does that.

## Requirements

- **MCPAPP-001**: An app reaches its own server and calls that server's tools visible to apps; it never reaches another server or calls another server's tool, visible or not, nor a tool of its own server hidden from apps.
  Required scenarios: own-server, other-server-refused, hidden-tool-refused
- **MCPAPP-002**: An app's message to its own server goes unasked only in a full-access chat or for an always-allowed app; otherwise it does not go unasked, and a message naming another server never does.
  Required scenarios: unasked-with-full-access, unasked-when-always-allowed, asked-otherwise

## Plan

- [x] `policy-table` Table tests over the tool bundle built with a changed
  `apps.cedar`, one per scenario, and a mutation test that every mutant but
  the three above breaks a row.

## Verification

- `crates/nessa-conversation/tests/conversation/app_call_table.rs`.
