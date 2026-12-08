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
- The policy file, `crates/nessa-conversation/src/infrastructure/tool_policy/cedar/apps.cedar`:
  a tool "whose `_meta.ui.visibility` names `app`, or says nothing, which is
  both".

## Observations and assumptions

- Whether the app is one at all, whether its server listed the tool and the
  size of its arguments are decided outside this policy (mcp-app-calls.md);
  these rules hold for the server, tool and mode the gateway hands Cedar.
- `app.other_server` and `app.other_server_tool` are forbids no permit
  overlaps: dropping either changes no answer today (rows D1, D2). They stay
  as written guards, so a later permit cannot open another server by
  accident. The reach rule is held twice: `app.own_server` without its
  condition changes no answer either, because `app.other_server` still
  refuses every other server (row D3).

## Requirements

- **MCPAPP-001**: An app reaches its own server and calls that server's tools visible to apps; it never reaches another server or calls another server's tool, visible or not, nor a tool of its own server hidden from apps.
  Required scenarios: own-server, other-server-refused, hidden-tool-refused
- **MCPAPP-002**: An app's message to its own server goes unasked only in a full-access chat or for an always-allowed app; otherwise the person is asked, and a message naming another server never goes unasked.
  Required scenarios: unasked-with-full-access, unasked-when-always-allowed, asked-otherwise

## Expected outcomes

| Row | Who asks what | Today | Source |
| --- | --- | --- | --- |
| D1 | Dropping `app.other_server` while no permit lets an app reach another server | no answer changes | kept as a guard (the policy's "And never another one") |
| D2 | Dropping `app.other_server_tool` while no permit lets an app call another server's tool | no answer changes | kept as a guard ("Never another server's tool, whatever it is") |
| D3 | `app.own_server` without `resource == principal.server` | no answer changes: `app.other_server` refuses the rest | the reach rule is written twice on purpose; each is the other's guard |

## Plan

- [x] `policy-table` Table tests over the tool bundle built with a changed
  `apps.cedar`, one per scenario, and a mutation test that every mutant but
  D1 to D3 breaks a row.

## Verification

- `crates/nessa-conversation/tests/conversation/app_call_table.rs`.
