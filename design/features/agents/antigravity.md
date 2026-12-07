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
- Quota is read only through `agy -p "/usage" --output-format json` (no model
  turn). Groups of buckets: `gemini-weekly`, `gemini-5h`, `3p-weekly`,
  `3p-5h`, each with `remaining_fraction` and `reset_time` (1970 means
  unknown). Each read refreshes quota at Google, so it is read on demand,
  never on a timer.
- The login is one keychain item that `agy` finds through `HOME`; Nessa never
  reads, copies or moves it. Releases are published per platform under
  `storage.googleapis.com/antigravity-public/antigravity-cli/<version>-<build>/`.

## Rules

- **AGENT-020**: Antigravity runs through its descriptor, its `VendorWire` (standard ACP with config options for model, thinking and mode), recorded wire fixtures from agy 1.5.25 and a pinned managed install, with no shared code naming it. An MCP call is attributed to its server and tool by splitting the flat name against the servers the session was opened with (the longest that fits); a name no opened server fits is a plain tool. Sign-in readiness asks only whether the keychain item is there (macOS), never its contents; on other hosts readiness is unknown and the first turn's sign-in error decides.
  Required scenarios: antigravity-conversation, antigravity-signed-out, antigravity-model-and-thinking, antigravity-mcp-tool
- **AGENT-021** [model]: An Antigravity turn that fails is read as a usage limit from one `agy usage --output-format json` read made after the failure, under the chat's own `HOME`, never on a timer: a Gemini bucket at `remaining_fraction` 0 makes it a limit whose reset is the latest reset among the Gemini buckets at 0, and any of them without a reported reset (1970) makes it Unknown; with no bucket at 0 only agy 1.5.25's own limit texts make it a limit, Unknown; the `3p-*` buckets never count; the limit carries the session's plan name and its `https` upgrade link from `_meta.antigravity.tier`, which the limit row shows. State page [antigravity-usage-limits](../../../docs/state/services/sdk/runtime/antigravity-usage-limits.md), model `AntigravityLimit.tla`.
  Required scenarios: antigravity-limit-timed, antigravity-limit-unknown-reset, antigravity-limit-text-only, antigravity-limit-plain-failure, antigravity-limit-read-fails, antigravity-limit-plan-row

### AGENT-021 settles the open questions

The questions [agent-descriptors.md](agent-descriptors.md) left open, for this agent:

- **Which window a turn uses.** Nessa binds only Gemini models in Antigravity, and Google puts them all in one group, so a turn uses `gemini-5h` and `gemini-weekly`. An error that names none is keyed by the read: the Gemini buckets at 0 are the windows that stopped it.
- **Newest or unknown.** One failed turn makes one read, and its answer belongs to that turn, so there is no second error to merge. Within the read, Unknown wins: a known reset on one window does not stand in for an unreported one.
- **Ties between snapshots.** Both Gemini windows at 0 means both must refresh, so the later reset wins.
- **The reset passing.** Google refreshes the window at its reset; the scheduled continuation is delivered only after that instant, on the gateway clock, exactly as for Claude and Codex. An Unknown limit schedules nothing and the next send tries again.
- **One owner for the reset.** `UsageLimit` keeps the instant; the scheduler reads it. The read only hands back buckets.
- **One sequence orders sends.** The read runs inside the failed turn, before its result is saved, so it cannot land on a later turn.
- **Per account.** The read runs under the chat's `HOME`, which is the account; one account per agent today, so the limit row names the plan and not yet an account (agent accounts phase 3 adds the name).

What the binary shows and what it does not: agy 1.5.25 answers a limit as a JSON-RPC error whose message is the upstream text, most likely `-32603`, with no bucket or reset in `data` (read from the binary, not yet from a live limit). The reader therefore never depends on the code: any failed prompt that is not a sign-in or a cancel makes the one read.

## Seams

Built in one pull request on `main` after the agent core refactor and the
fixture agent landed.

| Seam | Owns | Delivers |
| --- | --- | --- |
| Wire (lead) | `nessa-sdk` `acp/vendors/antigravity/`, `data/models.json` | `VendorWire` for Antigravity: initialize check, config options for model, thinking level and mode, approval modes, errors (`-32000` signed out, `429` limit), tier read from `session/new`; catalog models under provider `gemini` |
| Launch | `nessa-agent-install` pins, `scripts/agents/*`, composition, gateway sign-in, scripted agent, stress and golden capture | agy 1.5.25 pinned per platform (archive holds `antigravity`), installed launch `agy acp`, terminal sign-in `agy acp --login`, mock launch with `mock-agy`, scripted agent `antigravity` from the recorded frames, `mcp-clients.json` entry, stress `providerConversation` for Antigravity (access scenario `ask-auto`: it offers Ask and Auto only), golden capture |
| Desktop | `src/`, `protocol/defaults/agents-described*.json` | Antigravity in setup, model picker (provider `gemini`), Settings; the published one-colour mark; plan name and upgrade link move to AGENT-021, where the limit row shows them |
