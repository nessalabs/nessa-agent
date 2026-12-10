# Antigravity as an agent

## User intent

A person with a Google AI plan (or a free Google account) picks Antigravity
in Nessa, signs in once with Google the way `agy` itself does, and chats with
Gemini (or the other models their plan offers) in any project, the same way
they chat with Claude or Codex. When their quota runs out, Nessa says which
limit ran out and when it comes back.

Antigravity is Google's coding agent; its command-line program is `agy`, and
`agy acp` speaks the Agent Client Protocol. Gemini CLI no longer serves
personal accounts, so this is how Nessa supports Gemini.

## What was observed

Recorded on 2026-12-07 from agy 1.5.25 signed in with a Google AI Pro
account; redacted copies are in the project files
(`antigravity/capture/`). The mock that stands in for it is `mock-agy` from
`@nessalabs/mock-agents`.

- `initialize`: `agentInfo` `Antigravity ACP Server` / `1.5.25`;
  `auth.logout` only; auth methods `oauth-personal`, `oauth-business`,
  `gemini-api-key`, `agent-platform`, `terminal-login` (type `terminal`,
  args `--login`). `auth/status` and `quota/read` answer `-32601`.
- `session/new`: `configOptions` `model` (values `gemini-4-neon`,
  `gemini-4-carbon`, `gemini-4-hydrogen`, three orchestrators,
  `claude-opus-5-5`, `claude-sonnet-5-5`), `thought_level` (`low`,
  `medium`, `high`, `xhigh`), `mode` (`default`, `accept-edits`, `auto`,
  `plan`); the plan in `_meta.antigravity.tier` (`name`, `id`,
  `upgradeUri`). Signed out: `session/new` fails `-32000`
  `Authentication required`.
- An MCP call (recorded the same day, one turn calling a test server's
  `report_rows`): `tool_call` and every `tool_call_update` carry a flat
  `name` `mcp_<server>_<tool>` and `args` beside `rawInput`, which also holds
  `agy`'s own `toolSummary`; the permission request's `toolCall` is the same
  shape, with options `allow` (`allow_once`) and `deny` (`reject_once`) and a
  string request id. The thinking levels offered follow the model: Carbon
  offers `low`, `medium`, `high`.
- Prompt result `usage` carries input, output, cached read and write, and
  thought tokens; `usage_update` carries `used` and `size` (1,048,576).
- Quota is read only through `agy usage --output-format json` (the same answer
  as `agy -p "/usage" --output-format json`; no model turn, one round trip to
  Google, about 2 s, no TTY). Groups of buckets: `gemini-weekly`, `gemini-5h`, `3p-weekly`,
  `3p-5h`, each with `remaining_fraction` and `reset_time` (1970 means
  unknown). Each read refreshes quota at Google, so it is read on demand,
  never on a timer.
- The login is one keychain item that `agy` finds through `HOME`; Nessa never
  reads, copies or moves it. Releases are published per platform under
  `storage.googleapis.com/antigravity-public/antigravity-cli/<version>-<build>/`.

## Rules

- **AGENT-020**: Antigravity runs through its descriptor, its `VendorWire` (standard ACP with config options for model, thinking and mode), recorded wire fixtures from agy 1.5.25 and a pinned managed install, with no shared code naming it. An MCP call is attributed to its server and tool by splitting the flat name against the servers the session was opened with (the longest that fits); a name no opened server fits is a plain tool. Sign-in readiness asks only whether the keychain item is there (macOS), never its contents; on other hosts readiness is unknown and the first turn's sign-in error decides.
  Required scenarios: antigravity-conversation, antigravity-signed-out, antigravity-model-and-thinking, antigravity-mcp-tool
- **AGENT-021** [model]: An Antigravity prompt failure is a usage limit only when its message starts with one of agy 1.5.25's own limit texts, pinned in the recording (the third-party text is an Unknown limit with no read); only then does the worker read `agy usage --output-format json` once (bounded, cancellable, one read shared by every turn of the account waiting on it, never on a timer); the Gemini buckets at `remaining_fraction` 0 (or without the field, since agy leaves zero fields out) in that answer set the limit's reset to the latest of their resets, and any of them without a reported reset (1970), a reset not after the gateway clock, no Gemini bucket at 0, or a failed read leave it Unknown; the `3p-*` buckets never count; agy already ended the turn, so a Stop during the read is answered after the bounded read and the limit stands, and a waiter whose agent session is torn down detaches, the read killed only when its last waiter left; the limit carries the latest session's plan name and upgrade link from `_meta.antigravity.tier` (the link only when it matches the wire's `upgradeUrl` pattern), which the limit row shows. State pages [antigravity-usage-limits](../../../docs/state/services/sdk/runtime/antigravity-usage-limits.md) (model `AntigravityLimit.tla`) and [antigravity-usage-read](../../../docs/state/services/sdk/runtime/antigravity-usage-read.md) (model `AntigravityUsageRead.tla`). Provisional until a live limit is captured: the texts and the code come from reading the binary.
  Required scenarios: antigravity-limit-timed, antigravity-limit-unknown-reset, antigravity-limit-no-window-at-zero, antigravity-limit-past-reset, antigravity-limit-third-party-text, antigravity-limit-plain-failure, antigravity-limit-read-fails, antigravity-limit-stop-during-read, antigravity-limit-shared-read, antigravity-limit-plan-row

### AGENT-021 settles the open questions

The questions [agent-descriptors.md](agent-descriptors.md) left open, for this agent:

- **Which window a turn uses.** Nessa binds only Gemini models in Antigravity, and Google puts them all in one group, so a turn uses `gemini-5h` and `gemini-weekly`. agy's error names at most the five-hour window ("5-hour usage limit reached"); the read decides, since the weekly window may also be at 0: the Gemini buckets at 0 are the windows that stopped the turn, and the text's window is the kind only when the limit stays Unknown. The limit's kind is `FiveHour` for `gemini-5h`, `SevenDay` for `gemini-weekly`, and the kind of the later reset when both are at 0; when Unknown, the text's window (`FiveHour` for the five-hour text, `Unspecified` for the quota text).
- **Newest or unknown.** Within one read, Unknown wins: a known reset on one window does not stand in for an unreported one. Across errors, each failed turn keeps its own result; a delivered continuation is a new turn, and if it fails again its own limit is the one the row shows. Nothing is merged across turns or chats.
- **Ties between snapshots.** Both Gemini windows at 0 means both must refresh, so the later reset wins.
- **The reset passing.** Google refreshes the window at its reset, sometimes late. The scheduled continuation is delivered only after the instant, on the gateway clock, as for Claude and Codex. If Google is late or the clocks disagree, the continuation fails again, its read finds a reset not after the gateway clock, and the limit is Unknown: nothing is scheduled and the row never shows a time already past.
- **Success clears.** There is no account-wide limit state to clear: the limit row belongs to the failed turn, and the next turn that runs simply succeeds.
- **One owner for the reset.** `UsageLimit` keeps the instant; the scheduler reads it. The read only hands back buckets; the pure reader decides.
- **One sequence orders sends.** The read runs inside the failed turn, before its result is saved, so it cannot land on a later turn. Turns of different chats on one account share one in-flight read and keep nothing after it, so no order between chats is needed; one whose agent session is torn down detaches without taking the read from the others.
- **Per account.** The read runs with the agent's own launch environment (today the person's `HOME`, the one account; the account's folder once agent accounts land). In a sandbox the read runs where the agent runs; if it cannot (no login or no egress to Google), it fails and the limit is Unknown.

Accepted costs. A bucket just above 0 (Google may refuse before exactly 0) gives Unknown, so no auto-continue, until a live capture shows the threshold. A failure with a limit text waits up to 10 s for the read. Plain failures make no read and keep ordinary retry.

What the binary shows: agy 1.5.25 answers a limit as a JSON-RPC error whose message is the upstream text ("You have exhausted your quota on this model.", "5-hour usage limit reached", "5-hour third-party usage limit reached"), most likely `-32603`, with no bucket or reset in `data`, after its own silent retries. There is no structured field, so the pinned text is the decision fact here, the same way Claude's SDK prefix list is; a version move re-records the texts (AGENT-008).

## Seams

Built in one pull request on `main` after the agent core refactor and the
fixture agent landed.

| Seam | Owns | Delivers |
| --- | --- | --- |
| Wire (lead) | `nessa-sdk` `acp/vendors/antigravity/`, `catalog/models.json` | `VendorWire` for Antigravity: initialize check, config options for model, thinking level and mode, approval modes, errors (`-32000` signed out; usage limits in AGENT-021), tier read from `session/new`; catalog models under provider `gemini` |
| Limits (AGENT-021) | `nessa-sdk` `acp/executions/{usage_limit,worker}.rs`, `acp/vendors/antigravity/`, `agents/usage_limit.rs`, `session_storage/snapshot/errors.rs`; `nessa-projection`; `protocol/product/v1.json`; `src/conversation/model/usage-limit.ts` and the limit row | `UsageLimitFrame` gains `usage` and `now_ms`; `AcpProfile::usage_port` (Antigravity's process adapter, one read in flight per exact command, `HOME` in its environment); `UsageLimit` gains `plan` (name, https upgrade URL) saved with the result; `ConversationUsageLimit` gains `planName` and `upgradeUrl`, its `provider` enum gains `antigravity`; `reports_usage_limits: true`; the limit row shows the plan and Upgrade |
| Launch | `nessa-agent-install` pins, `scripts/agents/*`, composition, gateway sign-in, scripted agent, stress and golden capture | agy 1.5.25 pinned per platform (archive holds `antigravity`), installed launch `agy acp`, terminal sign-in `agy acp --login`, mock launch with `mock-agy`, scripted agent `antigravity` from the recorded frames, `mcp-clients.json` entry, stress `providerConversation` for Antigravity (access scenario `ask-auto`: it offers Ask and Auto only), golden capture |
| Desktop | `src/`, `protocol/defaults/agents-described*.json` | Antigravity in setup, model picker (provider `gemini`), Settings; the published one-colour mark; plan name and upgrade link move to AGENT-021, where the limit row shows them |
