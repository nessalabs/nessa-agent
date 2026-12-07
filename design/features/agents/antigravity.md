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

- **AGENT-020**: Antigravity runs through its descriptor, its `VendorWire`
  (standard ACP with config options for model, thinking and mode), recorded
  wire fixtures from agy 1.5.25 and a pinned managed install, with no shared
  code naming it.
  An MCP call is attributed to its server and tool by splitting the flat
  name against the servers the session was opened with (the longest that
  fits); a name no opened server fits is a plain tool. Sign-in readiness asks
  only whether the keychain item is there (macOS), never its contents; on
  other hosts readiness is unknown and the first turn's sign-in error decides.
  Required scenarios: antigravity-conversation, antigravity-signed-out,
  antigravity-model-and-thinking, antigravity-mcp-tool
- **AGENT-021** [model]: Usage limits per agent account (see
  [agent-descriptors.md](agent-descriptors.md) for the open questions this
  settles), with its state page and TLA+ model. Built after AGENT-020.

## Seams

Built in one pull request on `main` after the agent core refactor and the
fixture agent landed.

| Seam | Owns | Delivers |
| --- | --- | --- |
| Wire (lead) | `nessa-sdk` `acp/vendors/antigravity/`, `data/models.json` | `VendorWire` for Antigravity: initialize check, config options for model, thinking level and mode, approval modes, errors (`-32000` signed out, `429` limit), tier read from `session/new`; catalog models under provider `gemini` |
| Launch | `nessa-agent-install` pins, `scripts/agents/*`, composition, gateway sign-in, scripted agent, stress and golden capture | agy 1.5.25 pinned per platform (archive holds `antigravity`), installed launch `agy acp`, terminal sign-in `agy acp --login`, mock launch with `mock-agy`, scripted agent `antigravity` from the recorded frames, `mcp-clients.json` entry, stress `providerConversation` for Antigravity (access scenario `ask-auto`: it offers Ask and Auto only), golden capture |
| Desktop | `src/`, `protocol/defaults/agents-described*.json` | Antigravity in setup, model picker (provider `gemini`), Settings; the published one-colour mark; plan name and upgrade link move to AGENT-021, where the limit row shows them |
