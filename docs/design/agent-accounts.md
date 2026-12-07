# Several accounts per agent

Status: plan, 2026-12-07. Nothing here is built yet. Tracking issue: to be
opened with phase 0.

A person can have more than one Claude account and more than one Codex
account, for example a personal subscription and a work one. Today a gateway
runs every chat of an agent on one sign-in: whatever the gateway process
inherits (`~/.claude`, `~/.codex`, or `CLAUDE_CONFIG_DIR`/`CODEX_HOME` and the
login variables in its environment). This plan lets the person add named
accounts, pick one per chat, sign each in through the agent's own login, and
move a chat to another account between turns.

## What the vendors support

This design follows each agent's own documented way to keep accounts apart.
Nessa adds naming, choosing and switching on top; it does not invent a
credential format.

| Agent | One account is | Where its login lives | Source |
| --- | --- | --- | --- |
| Claude Code | one configuration directory (`CLAUDE_CONFIG_DIR`) | `.credentials.json` in that directory, or on macOS a Keychain entry keyed to that directory | [Authentication, Log in with multiple accounts](https://code.claude.com/docs/en/authentication#log-in-with-multiple-accounts), [credential management](https://code.claude.com/docs/en/authentication#credential-management) |
| Codex | one `CODEX_HOME` | `auth.json` in it, or the keyring entry `Codex Auth` keyed by a hash of the `CODEX_HOME` path | `codex-rs/login/src/auth/storage.rs` (`compute_store_key`), `codex-rs/config/src/types.rs` (`AuthCredentialsStoreMode`) |
| OpenCode, Kiro | an API key | the key Nessa already passes per launch | `composition/keyed_profile.rs` |

Command-line tools that keep several accounts (GitHub CLI, gcloud, the AWS
CLI) share one pattern: named accounts, the tool keeps its own secrets, one
default, and an override per process (`GH_CONFIG_DIR`, `--configuration`,
`AWS_PROFILE`). Nessa runs many chats at once, so it must use the per-process
override. Flipping one global "active account" would move every running chat.

Two vendor features are deliberately not used:

- Codex's app-server has experimental `accountSession/*` methods. A switch
  there is global to the process and pauses every turn, and Nessa runs
  `codex-acp`, which does not expose them.
- Sharing one agent's private session files between two account folders
  (links into `CODEX_HOME/sessions`, sqlite and lock folders) depends on an
  undocumented layout. Nessa keeps the chat's history itself and moves a chat
  between accounts with its existing handoff instead.

## Terms that shape the design

- A person signing in to the unmodified Claude Code with their own
  subscription is allowed. A third-party app offering Claude.ai login, or
  collecting, storing or relaying Claude.ai tokens, is not
  ([legal and compliance](https://code.claude.com/docs/en/legal-and-compliance)).
  So Nessa never reads, copies, uploads or syncs a subscription token. It
  creates the folder, runs the agent's own `claude auth login` or `codex
  login` with that folder, and points the agent at the folder.
- Keeping your own API keys in a secrets store is allowed. An API-key account
  keeps its key in the Nessa keychain items that already hold Claude, OpenCode
  and Kiro keys (`so.nessa.agent-credentials`).
- Plan limits assume ordinary, individual use, and the consumer terms forbid
  sharing an account. Nessa never switches account by itself, the limit row
  offers no switch, and one person's subscription never runs another
  person's chat.
- Open question for Anthropic, not decided by this plan: the
  [Agent SDK overview](https://code.claude.com/docs/en/agent-sdk/overview)
  says third parties may not offer claude.ai login "unless previously
  approved", including agents built on the Agent SDK, which
  `claude-agent-acp` is. This applies to today's single account as much as to
  several. Nessa also already stores a Claude OAuth token kind
  (`AgentCredentialKind::OAuthToken`, captured from `CLAUDE_CODE_OAUTH_TOKEN`);
  that belongs in the same question. The design keeps every subscription login inside the vendor's own
  flow so the answer does not change the architecture.

## The model

### Agent account

| Field | Meaning |
| --- | --- |
| `id` | `acct_` + 10 base32 characters, or `default` |
| `agent` | `claude` or `codex` (OpenCode and Kiro in phase 4) |
| `owner` | the person who added it; only their own chats may run on it |
| `label` | what the person calls it ("Personal", "Work"); unique per agent |
| `kind` | `default`, `folder` or `apiKey` |
| `revision` | moves on every committed change of the account |

- `default` is today's behaviour exactly: the gateway's inherited home and
  login variables. It always exists, cannot be removed, and can be renamed.
- `folder` gets a directory Nessa creates with mode 0700 under the gateway's
  data directory: `accounts/<agent>/<id>/`. The person never sees or types the
  path. Its login is whatever the agent's own login wrote there.
- `apiKey` (Claude only) holds a key in the Nessa keychain, item account
  `claude-api-key-<id>`. Codex has no `apiKey` kind: codex-acp only takes a
  key by writing it in plain text into `CODEX_HOME/auth.json`, so a Codex key
  stays on the `default` account as today.

One owner: the gateway's **account registry** (`nessa-gateway::agents::accounts`).
It decides what accounts exist, makes and deletes folders, and answers which
environment an account launches with. Its rows live in the gateway's local
store. No secret is in a row.

Name check: `ModelAccount` (team API keys behind the egress) and
`AgentProfile` (team chat presets) already exist. This is `AgentAccount`,
wire prefix `agentAccount.*`, and it is personal and per gateway.

### Where an account lives

An account belongs to the gateway it was made on. A personal subscription
login therefore stays on the person's own machine. A Cloud Box or another
gateway has its own accounts; signing in there happens inside that box, and
phase 3 shows that case without a Terminal button.

### Sign-in state

Not stored. The registry asks the agent itself, with the account's
environment:

- Claude: `claude auth status` (exit code, `authMethod`, `loginExpiresAt`) run
  with `CLAUDE_CONFIG_DIR` set, using the CLI that the pinned harness ships.
- Codex: `codex login status` with `CODEX_HOME` set (already done today for
  the one home).
- `apiKey`: the key exists.

The existing refused-sign-in evidence (`RefusedSignIns`) is keyed by agent
today. It becomes keyed by `(agent, account)`, so a refused Work login never
marks Personal as signed out, and signing in to Personal never clears Work's
card.

### Launch

The conversation's account is resolved at every harness open, like its model.
`provider_for_fixed` takes the account and builds the environment:

| Kind | Vendor home variable | Login variables (`ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, `CLAUDE_CODE_OAUTH_TOKEN`, `CODEX_API_KEY`, `OPENAI_API_KEY`) |
| --- | --- | --- |
| `default` | inherited, as today | inherited, as today |
| `folder` | the account's folder | all removed, so the folder's login is the one used (Claude ranks environment keys above `/login`) |
| `apiKey` (Claude) | a fresh empty folder per account, so no stray login is read | only the account's key |

Nessa's own stored credential (`AgentCredentialSource`, injected at every
open by `CredentialedClaudeProvider`) is read per account: `default` reads
today's items, `apiKey` reads its own item, `folder` reads none. Without that,
a stored key would outrank the folder's login and a Work chat would run on
the default key.

Five places build a provider today (`provider_for_fixed`,
`provider_for_managed_adapter`, `resolve`, the `resolve_for` default
shortcut, `resolve_placed`/`resolve_briefed`), and readiness is cloned from
the default. The account becomes a parameter of `ConversationAgentSource` and
of the one provider builder, so the compiler makes every path take it. This
lands inside the agent-core refactor if that refactor goes first.

Every opening, not only a turn, goes through one admission that checks the
account and takes a lease: a turn, a resume after restart, a read, a
scheduled delivery, an app call, and the eraser that deletes a chat's native
session (which lives in that account's folder).

### A chat's account

- `Conversation.account` sits beside `agent` and `model`, never null; old
  stores are reset, not migrated (alpha rule).
- A project's `ChannelDefaults` gains one default account per agent. A new
  chat takes it; with none set it takes `default`.
- A scheduled usage-limit continuation records the account it was blocked on.

### Switching account

A switch is the existing handoff (`service/handoffs.rs`), generalised from
"another agent" to "another agent or account". The pending row names
`(agent, model, account)`, and the rule `prior <> requested` compares all
three. It applies only between turns: the slot is idle, the old harness is
suspended, and the next opening runs the pending target with the chat's
history handed over. A new folder has no native session to resume, so the
handoff is the only correct path even for the same agent.

A turn never silently runs on another account. If the chat's account was
removed, or is signed out, the turn is refused before launch with
`account_unavailable` or the sign-in card, and nothing runs.

### Usage limits

`ConversationUsageLimit` gains the account's id and label. The limit row says
which account hit its limit and when it resets, and nothing more. Nessa never
moves a chat to another account, and the limit row does not offer one: a
one-tap move to a second subscription at the moment a limit hits reads as
getting round the limit. The person can still change the chat's account from
the composer's account row at any time, which is the same switch. Switching
cancels the turn's scheduled continuation.

### Removing an account

Allowed for any account but `default`. The registry marks it removing, so no
new opening may take it. It suspends the account's idle harnesses (a harness
stays alive between turns and is not parked while someone follows the chat),
waits only for running turns, runs the agent's own logout with its
environment (best effort, so the Keychain entry goes too), then deletes the
folder and the row. After a restart it carries on only once the durable
process-use evidence shows no harness from before the restart still runs on
the folder (harnesses are their own process group and can outlive a killed
gateway). Chats on it keep the id and refuse their next turn
with `account_unavailable` and an offer to pick another account.

## Decisions the models forced

Writing the three models turned up gaps in the first draft. These are the
answers, and the pages model them.

Registry:

- The start sweep of orphan folders runs before the gateway serves any
  request, so it can never race an add.
- A row left `removing` by a restart carries on removing at the next start.
  The agent's logout must be safe to run twice.
- A removing account's label stays taken until its row is deleted.
- An `apiKey` account's empty folder and keychain item go with the same
  removal.
- If the agent's own logout fails, removal still deletes the folder, and the
  answer says the vendor's stored login may remain (the person can sign out
  in that agent). Nessa never edits the Keychain itself.
- Leases live in memory. Harness processes run in the gateway's process scope
  and end with it; phase 1 must confirm no harness outlives a gateway exit,
  since a removal after restart assumes no live lease.
- An opening holds a lease from admission until its process ends.

A chat's account:

- A switch's version is its request id, which the handoff id is already made
  from. An opening's answer for any other version is dropped.
- A scheduled continuation keeps its account. If that account is removed or
  signed out before it is due, delivery is refused and the chat shows the
  same card a send would.
- The scheduled row's stale-work token is agent, model and account. Selection
  invalidation gains an account kind.
- `switch` today refuses `record.agent() == Some(agent)`. It becomes a
  refusal only when agent, model and account are all unchanged.

Sign-in:

- A settled turn reports its account, so evidence is filed under
  `(agent, account)`. A turn result for a removed account is ignored, and
  removal drops that account's evidence.
- An account's sign-in version is: for `folder`, a digest of the agent's own
  status answer (`claude auth status` JSON or `codex login status`) together
  with the folder's credentials file stamp; for `apiKey`, the keychain item's
  digest; for `default`, today's `sign_in_version`.
- Setup (`GET /onboarding/agents`) keeps asking about the `default` account
  only. Settings › Accounts shows every account.
- Status checks of several accounts run concurrently, at most four at a time,
  each sharing in-flight work and keeping the existing 5 second deadline.

## Review round 1

An independent review of the plan and models against the source found these.
Where this section disagrees with text above, this section wins.

- **Owner.** An account belongs to the person who added it. Only a
  conversation owned by that person may run on a `folder` or `apiKey`
  account. A group-owned or shared chat, and any chat on a team gateway,
  runs on `default` (or the team's model accounts) only. A project's default
  account is kept per person, not in `ChannelDefaults`, so a shared project
  never puts one member's subscription under another member's chat.
- **When the agent changes, the account follows the person.** A switch of
  agent, a team profile (`conversation.setProfile`), or a model change that
  crosses agents resolves the account to that person's default for the new
  agent. A fork and a thread an agent starts take the source chat's account,
  and are refused with `account_unavailable` if it is gone.
- **The switch row carries the account.** `agent_switches` and
  `same_request` gain the account; the CHECK compares agent and account.
- **Sign-in version.** A digest of `claude auth status` moves on every token
  refresh and does not move when the same account signs in again with no
  file. The version is the account's own credential stamp instead: the
  folder's `.credentials.json` mtime, or on macOS the modified date of the
  Keychain item keyed to that folder, the way `keychain_version` reads it
  today. `claude auth status` is used only for the yes or no and for
  `loginExpiresAt`, and only after phase 1 checks the CLI the harness ships
  has it.
- **Status checks** share the existing single probe slot; there is no
  separate limit of four.
- **Sign-in command.** `agentAccount.signInCommand` answers the bundled CLI's
  path and the canonical folder path, byte for byte the spelling the probe and
  the vendor keyring use. The desktop escapes twice (a shell word inside an
  AppleScript string) and a test covers a path with spaces and quotes.
- **One writer for keys.** API keys stay written by the desktop
  (`save_api_key.rs`), now per account item. `agentAccount.setKey` is dropped.
- **Remote gateways** (Cloud Box, SSH hosts) offer only `default` and Claude
  `apiKey` accounts in this plan. Signing a folder account in on a remote
  machine needs a relayed device-code login, which waits on Anthropic's
  answer below.
- **Models.** Removal liveness (removal completes once turns end, with
  fairness on suspend and end), process alive kept apart from lease held,
  sign-out during a running turn, non-turn openings and the eraser, and a
  second account that is launched and removed are added to the models.

## Wire

| Method | Answer | Notes |
| --- | --- | --- |
| `agentAccount.list` | accounts per agent with sign-in state, `loginExpiresAt` when known, revision | readiness folds in here |
| `agentAccount.add {agent, label, kind, requestId}` | the account | folder made before the row commits; a crash leaves an orphan folder the next start sweeps |
| `agentAccount.rename {id, label, expectedRevision}` | the account | |
| `agentAccount.remove {id, expectedRevision}` | `removing`, then a change event when gone | |
| `agentAccount.signInCommand {id}` | program and environment for the desktop to run | local gateway only; the desktop quotes it |
| `conversation.switchAgent` | gains optional `account` | same-agent account switch allowed |
| `channel.setDefaults` | gains `accounts` | |

Every new product method names `result` in `manifest.json`.

## Phases

| Phase | Scope | Depends on |
| --- | --- | --- |
| 0 Contracts | this page, the three state pages and their models and controls, domain types, wire schema, store schema, stress fixture (scripted agent reports which account folder it launched with) | none |
| 1 Gateway | registry and store, folders, per-account probe, launch seam, leases, removal, refused sign-in keyed by account, `agentAccount.*` | 0 |
| 2 Conversation | `Conversation.account`, per-person defaults, owner check, switch generalised (agent, profile, fork, child threads), refusal before any opening, usage-limit account, scheduled continuation keeps account | 0 (merges after 1) |
| 3 Desktop | mock first (emil-design-eng skill), then Settings › Accounts rows for Claude and Codex, composer account row when an agent has two or more, sign-in card names the account and signs that one in, limit row names the account | 0, mock approved; merges last |
| 4 Later | OpenCode and Kiro as key accounts, limit windows per account | 3 |

Stress steps (one file each in `verification/desktop/scripts/stress-steps/`):
`agentAccounts` (two folder accounts, each chat launches with its own folder,
removal waits for a running chat), `accountSwitch` (switch between turns,
history carried, a stale switch answer dropped), `accountSignIn` (Work
refused, Personal still ready, card names Work), `accountLimit` (the limit row names the account; a switch from the
composer cancels the scheduled continuation).

## State pages

- [Agent accounts](../state/services/gateway/agent-accounts.md): the
  registry, folders, leases and removal.
- [A chat's account](../state/services/gateway/conversation-account.md): the
  account choice, switching between turns, refusal before launch, usage
  limits.
- [An account's sign-in](../state/services/gateway/agent-account-sign-in.md):
  readiness and refused-sign-in evidence keyed by account; replaces
  [agent sign-in evidence](../state/services/gateway/agent-sign-in-evidence.md)
  when phase 1 lands.
