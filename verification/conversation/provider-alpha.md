# Coding agent alpha acceptance

[Issue #1521](https://github.com/nessalabs/nessa-agent/issues/1521) requires
both deterministic stress coverage and a separate, authorized real-provider
run. A scripted provider response does not count toward live acceptance.

## Deterministic browser eval

`verification/eval/turns/stories/turn-provider-conversation-lifecycle.ts`
(`TURN-001|provider-conversation-lifecycle`) exercises `codex`, `claude`,
`opencode`, and `kiro` in a local world against pinned mocks and Chromium:
first reply (`session/new`), tool review and settlement (`Allow once`),
cold gateway restart and session resume (`session/resume`), and Kiro's
refused `mode-elsewhere` model change.

## Opt-in live procedure

Use an authorized test account and an isolated Nessa profile on a Mac with
the candidate native app. Use a disposable workspace and no real project
files. Record the candidate commit and built app revision, the installed
runtime revision, and a result for each step. Don't publish account names,
login URLs, credentials, or raw provider logs.

1. Download the provider from the Nessa app or provision it with the Nessa
   installer. Open the provider's setup card from a new conversation. Use
   **Sign in** for Codex and Claude, or save the authorized Zen key for
   OpenCode. Accept only **Ready**, not a successful login launch. OpenCode is
   not a choice in the first-run onboarding picker.
2. In the new conversation, keep Ask enabled and send: `Remember the marker
   NESSA-1521-<agent>-<run>. Reply with that marker only and use no tools.`
   Record the displayed assistant reply and completed turn.
3. Request one harmless operation that requires an explicit one-time review.
   For Claude, ask it to write a distinct marker file in the disposable
   workspace with its shell tool. For Codex, ask it to write the marker to a
   dedicated scratch directory outside the conversation workspace and OS temp
   roots, where its sandbox must request escalation. Check the card names the
   intended path and approve once. Require a completed tool row and verify the
   marker file. An automatic allow, or a tool refusal with no card, is not a
   pass. OpenCode's fixed plan policy denies shell, writes and MCP tools and
   allows file reads without asking; it asks before reading an MCP resource.
   Ask OpenCode to read one named resource from an MCP server the
   conversation has, with its `read_mcp_resource` tool. Check the card names
   the server and URI, approve once, and require a completed tool row holding
   the resource's text.
4. Close the window and reopen the existing conversation from the sidebar in
   the same profile. To qualify a cold reopen, also restart the owning gateway
   through its supported service control and wait for it to become ready;
   closing the window alone keeps the gateway alive. Require earlier history to
   appear, then ask it to repeat the marker from the first message **without
   including the marker in the follow-up**. Record a completed reply with the
   correct marker on the original conversation ID. A replacement conversation,
   a direct vendor CLI run, or a browser-only fixture cannot qualify.

## Cloud evidence

`nessa install-agent NAME` at
`c9b2ace1aec5dbc73e610c0aa81a1b96a8558011` installed all three pinned runtimes
in isolated Linux x86-64 namespaces. The first command returned
`downloaded:true` and retained Started → Verified → Installed; the second
returned `downloaded:false`. This qualifies the product CLI installer, not a
signed-in app conversation.

In an isolated Linux namespace the product gateway also started with
`nessa server --provision-local --runtime DIR` and source-matched debug runtime
resources. The catalog listed all three, the install offers reported
`installed:true`, and `GET /onboarding/agents` reported
`needs-authentication` for each. The public Zen model catalog returned HTTP
200 and included MiniMax M3; no authenticated generation was attempted.

| Provider | Linux install | Live conversation gate |
| --- | --- | --- |
| Codex | Passed, `0.154.0-linux-x64` | Blocked: authorized Codex account and native sign-in needed. |
| Claude | Passed, `0.3.257` | Blocked: authorized Claude account and native sign-in needed. |
| OpenCode | Passed, `1.18.31` | Blocked: authorized Zen key needed for a live turn. |

### OpenCode's MCP resource review

The shipped policy (`SESSION_POLICY` in
`crates/nessa-sdk/src/infrastructure/acp/vendors/opencode/sessions/binding.rs`) asks
before `read` of any `mcp:<server>:<uri>` pattern, which is how OpenCode
checks `list_mcp_resources` and `read_mcp_resource`. The opt-in
`pinned_binary_asks_before_an_mcp_resource_read_under_the_shipped_policy`
test drives the pinned binary with a scripted local model and a local MCP
server under that exact policy:

```bash
NESSA_PINNED_OPENCODE_BINARY=/path/to/opencode-1.18.31 \
  cargo test -p nessa-sdk --lib -- --ignored \
  pinned_binary_asks_before_an_mcp_resource_read_under_the_shipped_policy
```

It requires one request naming the server and URI, correlated to the tool
call; Allow once completes the read with the resource text; Reject and a
withdrawn review fail the call and the server never sees a read; a URI ending
in `.env` is denied without a request; a file read still completes without
one. A resource whose name ends in `.env.example` still asks. The same harness
under the previous policy finds no request.
