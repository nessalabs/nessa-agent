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
- Rows expect what the product reads from the policy, not only allow or
  deny: for a reach or a tool call, the refusal `admit_app_question` sends
  (`mcp_server_mismatch` or `mcp_tool_not_for_app`, chosen by which rule
  refused); for a message, whether `message_skips_review` lets it go
  unasked.
- Mutants are per policy (dropped, flipped), per `when` clause, per
  top-level operand of a clause and per string member of a set. Three change
  no answer the product sends, and the table pins them as the accepted
  survivors, each because a forbid already decides every request it touches:
  `app.own_server` without its condition and `app.other_server` dropped
  (`app.other_server` refuses every other server, and a refused reach is
  always `mcp_server_mismatch`), and `app.visible_tool` without
  `resource.server == principal.server` (`app.other_server_tool` refuses
  every other server's tool). Dropping `app.other_server_tool` is caught: the
  refusal turns into `mcp_tool_not_for_app`.

## Requirements

- **MCPAPP-001**: An app reaches its own server and calls that server's tools visible to apps; it never reaches another server or calls another server's tool, visible or not, nor a tool of its own server hidden from apps.
  Required scenarios: own-server, other-server-refused, hidden-tool-refused
- **MCPAPP-002**: An app's message to its own server goes unasked only in a full-access chat or for an always-allowed app; otherwise it does not go unasked, and a message naming another server never does.
  Required scenarios: unasked-with-full-access, unasked-when-always-allowed, asked-otherwise

## Plan

- [x] `policy-table` Table tests over the tool bundle built with a changed
  `apps.cedar`, asked through `admit_app_question` and
  `message_skips_review`, one per scenario, and a mutation test that every
  mutant but the three above breaks a row.

## Verification

- `crates/nessa-conversation-stores/tests/conversation/app_call_table.rs`.
