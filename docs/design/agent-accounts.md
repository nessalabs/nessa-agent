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

Two rules carry the design. Each fact has one owner.

1. **The account registry owns every process that touches an account
   folder.** A harness, the eraser, a status check and a logout all start
   through one admission that checks the account and takes a lease. Nothing
   else opens a folder.
2. **One function decides a chat's account.** Every path that sets a chat's
   owner, agent or account (create, switch, profile, owner transfer, fork, a
   thread an agent starts) asks the same rule and goes through the switch
   journal. No path writes the account by itself.

### One account view, one admission rule

Every other part reads an account through one view the registry publishes,
and asks one question of it. Nothing keeps its own copy.

- **Presence:** `active`, `removing` or `gone`. Marking an account removing
  drops its sign-in evidence, clears it as anyone's default, and shows it as
  "Removing" in `agentAccounts.list`.
- **Signed in:** the registry's cached answer from the agent's own status
  check, checked again when the account's credential stamp moves. Refused-turn
  evidence only drives the sign-in card, which is advice; it never blocks an
  opening by itself.
- **`admissible(account, purpose)`**, defined once in the registry:
  presence `active`, and for `turn`, `resume`, `read`, `delivery`, `app` and
  `warmup`, signed in. `erase` and `status` need presence `active` only.
  `logout` is the one purpose admitted on a `removing` row, and only for the
  removal itself. The chat model, the sign-in model and the code all use this
  predicate; none restates it.
- An opening while a switch is pending runs the pending target (as handoffs do
  today), so admission asks about the pending row's account.

### Agent account

| Field | Meaning |
| --- | --- |
| `id` | `acct_` + 10 base32 characters, or `default` |
| `agent` | `claude` or `codex` (OpenCode and Kiro in phase 4) |
| `owner` | the person who added it; only chats that person owns may run on it |
| `label` | what the person calls it ("Personal", "Work"); unique per agent and owner |
| `kind` | `default`, `folder` or `apiKey` |
| `state` | `active` or `removing` |
| `revision` | moves on every committed change of the account |

- `default` is today's behaviour: the gateway's inherited home and login
  variables, and Nessa's stored credential. It always exists, cannot be
  removed, and can be renamed. It is the only account a group-owned chat may
  use.
- `folder` gets a directory Nessa creates with mode 0700 under the gateway's
  data directory: `accounts/<agent>/<id>/`. The person never sees or types the
  path. Its login is whatever the agent's own login wrote there.
- `apiKey` (Claude only) holds a key in the Nessa keychain, item account
  `claude-api-key-<id>`. Codex has no `apiKey` kind: codex-acp only takes a
  key by writing it in plain text into `CODEX_HOME/auth.json`, so a Codex key
  stays on the `default` account as today.

The **account registry** (`nessa-gateway-machines::agents::accounts`) owns rows,
folders, keys and admission. Its rows live in the gateway's local store, with
no secret in a row. It is the only writer and deleter of an account's keychain
item; phase 1 moves the desktop's Claude key save (`save_api_key.rs`) onto
`agentAccounts.setKey`, after checking why that save was put in the desktop
(Keychain access prompts are the likely reason).

Name check: `ModelAccount` (team API keys behind the egress) and
`AgentProfile` (team chat presets) already exist. This is `AgentAccount`,
wire prefix `agentAccounts.*`, and it is personal.

### Where an account can run

An account belongs to the gateway it was made on and to the person who made
it. A personal subscription login therefore stays on that person's machine
and under that person's chats.

- A group-owned or shared chat, and every chat on a team gateway, runs on
  `default` only (and the team's model accounts behind it).
- A chat whose harness runs on another host (a sandbox runner, a Cloud Box, an
  SSH host) may use `default` or a Claude `apiKey` account. A folder does not
  exist there, and a host's own `apiKeyHelper` outranks a folder login.
- Signing a folder account in on a remote machine would need a relayed
  device-code login. That waits on Anthropic's answer above.

### Admission, leases and processes

Every opening goes through one admission in the registry:
`admit(account, purpose)` with purpose `turn`, `resume`, `read`, `delivery`,
`app`, `warmup`, `erase`, `status` or `logout`, answered by
`admissible` above.

- On yes it takes a lease and writes a durable **process record** before the
  process can do anything: account, purpose, gateway run id, process group id
  and start time. The child is spawned held on a pipe and released only once
  its record holds the group id, so a crash between spawn and record cannot
  leave a group the start-up step does not know about.
- When the process ends, the lease and the record go.
- At start, before serving anything, the registry reads records from older
  gateway runs. Harnesses are their own process group (`process_group(0)`)
  and can outlive a killed gateway. For each record whose group still runs
  with the same start time, the registry ends that group, then deletes the
  record. "No process from before the restart" is therefore something the
  gateway does, not something it waits for.

A running turn's slot belongs to the conversation service. The registry never
ends a busy harness. To end idle harnesses it asks the conversation service,
which suspends through the same submission lock a send takes
(`stop_and_release(..., AgentEnd::Suspend)`), so a next turn and a suspension
cannot both win.

### Sign-in state

The registry asks the agent itself, through an admitted `status` process with
the account's environment and the CLI the pinned harness ships:

- Claude: `claude auth status` (exit code, and `loginExpiresAtMs` when the
  shipped CLI has it; phase 1 checks this).
- Codex: `codex login status` with `CODEX_HOME` set.
- `apiKey`: the key exists.

Status checks share the existing single probe slot and its 5 second deadline.

Refused-sign-in evidence (`RefusedSignIns`) is keyed by `(agent, account)`. A
settled turn reports its account. A result for a removed account is ignored,
and removal drops that account's evidence. So a refused Work login never marks
Personal signed out, and signing in to Personal never clears Work's card.

An account's sign-in version is its own credential stamp, read where that
agent keeps the login (see the vendor table):

- Claude `folder`: the folder's `.credentials.json` modified time, or on
  macOS the modified date of the Keychain item keyed to that folder (as
  `keychain_version` reads it today).
- Codex `folder`: `auth.json` in that `CODEX_HOME` when the store mode is
  file, or the modified date of the `Codex Auth` keyring item named by the
  folder's `compute_store_key` when it is keyring; in auto mode, both, and the
  stamp is the newer. The status answer is never the stamp.
- `apiKey`: the keychain item's stamp. `default`: today's `sign_in_version`.
A revoked login cannot refresh, so its stamp does not move until someone
signs in. The stamp can also move for other reasons (a successful refresh,
an MCP sign-in stored in the same place). Then the card clears early and comes
back on the next refused turn; it never stays up after a real sign-in.

Setup (`GET /onboarding/agents`) keeps asking about the `default` account.
Settings › Accounts shows every account.

### Launch

The launch identity is `(agent, account, model)`. Account kinds, login
variables and which kinds an agent offers come from its descriptor (the
refactor's single agent list); shared code never names an agent. Claude
offers `default`, `folder`, `apiKey`; Codex `default`, `folder`; an agent
added later lists its own (Antigravity: its Mac login, an API key, a cloud
project). The descriptor's inherited variables exclude every login variable
for `folder` and `apiKey`. The builder calls the registry's gate with
`(identity, purpose)` before each spawn and after the process ends. It is a parameter of
`SessionAgentSource` and of the one provider builder, which the agent-core
refactor introduces. Every place that builds a launch takes it:
`provider_for_fixed`, `provider_for_managed_adapter`, `resolve`, the
`resolve_for` default shortcut, `resolve_placed`/`resolve_briefed`, the
eraser (`erase_with`/`erase_in`; `ProviderSessionEraser::erase` gains the
identity), and the readiness probes (`managed_evidence`, `observe_keyed`).

| Kind | Vendor home variable | Login variables (`ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, `CLAUDE_CODE_OAUTH_TOKEN`, `CODEX_API_KEY`, `OPENAI_API_KEY`) | Nessa's stored credential |
| --- | --- | --- | --- |
| `default` | inherited, as today | inherited, as today | today's items |
| `folder` | the account's folder | all removed (Claude ranks them above `/login`) | none |
| `apiKey` (Claude) | a fresh empty folder per account | only the account's key | its own item |

`AgentCredentialSource::read` takes the account. Without that, a stored key
would outrank the folder's login and a Work chat would run on the default key.

### A chat's account

`Conversation.account` sits beside `agent` and `model`, never null. A store
from before the first version Nessa keeps starts again ([saved data](../../design/features/gateway/saved-data.md)). The scheduled continuation records the
account. A chat records every account it has opened on, and its deletion
erases the native session in each of them (today a deletion erases only the
last provider session, which an agent switch already leaves behind).

The one rule, `account_for(owner, agent, requested)`:

- A `requested` account is kept only if it is active, belongs to `agent`, and
  Cedar allows `owner` to use it. Whether a chat's owner may run on an account
  is a policy decision, so it goes through `AgentAccountPolicyEvaluator`
  (action `agentAccount.use`): Rust hands Cedar the chat's owner and the
  account's owner, agent and kind as facts, and the policies say that a
  person may use `default` and their own accounts, and a group only `default`.
- Otherwise the answer is the owner's default for `agent` if it is active:
  the person's own default per agent, which the registry owns
  (`agentAccounts.setDefault`, cleared when that account is marked removing);
  else `default`. A group owner always gets `default`.

Who calls it:

| Path | `requested` | Applied |
| --- | --- | --- |
| New chat | the person's default for the agent | at create |
| Switch from the composer | the picked account | through the switch journal, between turns |
| Change of agent, team profile (`sessions.setProfile`) | none | through the switch journal |
| Owner transfer (`owners.set`) | the chat's account | through the switch journal; a move to a group lands on `default`. `owners.set` moves a whole channel: it is refused unless every chat it moves is idle, owes no turn and has no pending switch, and every rebind row is written in the owner-move transaction. A rebind is retried until it applies (never given up like a person's switch). While a group chat's rebind waits on a signed-out `default`, it shows the sign-in card for `default` |
| Fork, a thread an agent starts | the source chat's account | at create; refused with `account_unavailable` instead of falling back |

### Switching account

A switch is the existing handoff (`service/moving/handoffs.rs`), generalised. The
pending row and `same_request` name `(agent, model, account)`. `switch`
refuses only when agent and account are both unchanged (a model change alone
stays `setModel`), and the `agent_switches` CHECK compares agent and account.
It applies only between turns: the slot is idle, the old harness is
suspended, and the next opening runs the target with the chat's history
handed over. A new folder has no native session to resume (the restoration
fingerprint already hashes `CLAUDE_CONFIG_DIR`/`CODEX_HOME`), so the handoff
is the only correct path even for the same agent.

The history decides whether a switch happened, as today. An opening is given
up only after its process is confirmed stopped, so no late answer can arrive
after the journal moved on.

A turn never silently runs on another account. If the chat's account was
removed or is signed out, the opening is refused before launch with
`account_unavailable` or the sign-in card, and nothing runs.

### Usage limits

`SessionUsageLimit` gains the account's id and label. The limit row says
which account hit its limit and when it resets, and, when the agent reports
it, that account's plan and its upgrade link (AGENT-021), and nothing more. Nessa never
moves a chat to another account, and the limit row does not offer one: a
one-tap move to a second subscription at the moment a limit hits reads as
getting round the limit. The person can change the chat's account from the
composer at any time, which is the same switch, and switching cancels the
turn's scheduled continuation. The scheduled row's stale-work token is agent,
model and account; selection invalidation gains an account kind. A
continuation whose account was removed or signed out before it is due is
refused at delivery and shows the same card a send would.

### Adding, signing in, removing

- **Add.** The folder is made before the row commits. A crash between leaves
  an orphan folder. The registry sweeps folders with no row at start, before
  serving. After a removal it sweeps only the removed account's own path:
  sweeping every folder without a row would delete the folder of an add still
  in flight.
- **Sign in.** `agentAccounts.getSignInCommand` answers for an active `default`
  or `folder` account, asked by the desktop of the gateway on its own machine: the program HostRuntimes resolved
  for the agent (HOSTRT-010), its `terminal_sign_in` words, and for a folder
  account the canonical folder path, byte for byte the spelling the probe and
  the vendor keyring use. It refuses `agent_signs_in_with_its_provider` when
  the account runs on a third-party provider, as the agent itself reports it
  for the account's launch (Claude on Bedrock or Vertex, Codex on a custom
  `model_providers` entry), because the agent's own login would not reach
  that provider. The desktop's sign-in card asks for the person's default
  account for the agent and offers Terminal sign-in only for the built-in
  `default` kind. The desktop runs it in Terminal, escaping twice (a shell
  word inside an AppleScript string), with a test for a path with spaces and
  quotes. That Terminal login is the person's own process and takes no lease.
- **Remove.** Not allowed for `default`. The registry marks the row
  `removing` (its label stays taken), so admission refuses new openings. It
  asks the conversation service to suspend idle harnesses on that account,
  waits for running turns and other leases, runs an admitted `logout` (safe
  to run twice; if it fails, the answer says the vendor's stored login may
  remain), deletes the folder and the keychain item, deletes the row, and
  sweeps its own path. A row left `removing` by a restart carries on after the start-up
  process sweep. If the person's Terminal login is still running during or
  after a removal, it can make the deleted path again and leave a vendor login
  keyed to it. The post-removal sweep deletes a folder made before it; one made
  later has no row, so nothing admits it, and the next start sweep deletes it.
  Account ids are never reused, so no new account inherits that path. The
  answer tells the person to sign out in that agent if they had a sign-in
  open.
- Chats on a removed account keep its id and refuse their next opening with
  `account_unavailable` and an offer to pick another account. A deleted chat
  on a removed account settles its erasure as done, since the folder that
  held its native session is gone.

## Wire

| Method | Answer | Notes |
| --- | --- | --- |
| `agentAccounts.list` | accounts per agent with sign-in state, `loginExpiresAtMs` when known, revision | readiness folds in here |
| `agentAccounts.add {agent, label, kind, requestId}` | the account | folder made before the row commits; a crash leaves an orphan folder the next start sweeps |
| `agentAccounts.rename {id, label, expectedRevision}` | the account | |
| `agentAccounts.delete {agent, id, expectedRevision}` | the account, `removing`; gone from the next list once its removal ends | how its logout ended is in the change record |
| `agentAccounts.getSignInCommand {id}` | program and environment for the desktop to run (`default` or `folder`) | the desktop asks only the gateway on its own machine and quotes it; third-party providers refused |
| `agentAccounts.setKey {agent, id, key, expectedRevision, requestId}` | the account (`keySet`, never the key) | Claude `apiKey` accounts, the owner's own; the registry is the only keychain writer |
| `agentAccounts.setDefault {agent, id}` | | the person's own default per agent |
| `sessions.setAgent` | gains optional `account` | same-agent account switch allowed |

Every new product method names `result` in `manifest.json`.

## Phases

| Phase | Scope | Depends on |
| --- | --- | --- |
| 0 Contracts | bring the three models onto the one account view and `admissible` (round 3), domain types, wire schema, store schema (accounts, per-person defaults, process records in the gateway's local store), stress fixture (scripted agent reports which account folder it launched with) | agent-core refactor's contract commits |
| 1 Gateway | registry and store, folders, admission with durable process records and the start-up process sweep, per-account status checks, launch identity through every builder (on the agent-core refactor), credentials by account, removal, refused sign-in keyed by account, `agentAccounts.*` | 0, agent-core refactor |
| 2 Conversation | `Conversation.account`, `account_for` and every caller (create, switch, profile, owner transfer, fork, child threads), per-person defaults, suspension on the registry's request, refusal before any opening, deletions and scheduled continuation record the account, usage-limit account | 0 (merges after 1) |
| 3 Desktop | mock first (emil-design-eng skill), then Settings › Accounts rows for Claude and Codex, composer account row when an agent has two or more, sign-in card names the account and signs that one in, limit row names the account | 0, mock approved; merges last |
| 4 Later | OpenCode and Kiro as key accounts, limit windows per account | 3 |

Phase 0 as built:

- `nessa_types::agents::accounts`: `AgentAccountId` (`default` or `acct_` and
  ten base32 characters), `AccountPresence`, and `admissible(presence,
  signed_in, purpose)`, tested against the models' rule for every input.
  `OpeningPurpose` names all nine purposes (`Delete` is erase, `StatusProbe`
  is status); `AccountRef::Registered` holds an `AgentAccountId`.
- The three models share one `Admissible` block word for word
  (`scripts/state-docs/account-view.test.mjs`).
- `nessa_gateway_machines::agents::domain::accounts::AgentAccount`: the row, with the
  descriptor's account kinds and an owner only for added accounts. The owner
  is a fact; who may use an account is Cedar's answer through the
  `AgentAccountPolicyEvaluator` port, whose adapter arrives with
  `account_for` in phase 2.
- Store: `agents/infrastructure/accounts/schema.sql` (rows, ids never reused,
  labels unique per agent and owner while removing, per-person defaults
  cleared by marking removing, process records that keep their row). A
  store from before version 3 is deleted and made again, and the start sweeps
  the folders its accounts left; a later version is upgraded or refused.
- Wire: the `AgentAccount*` shapes in `protocol/product/v1.json`. The
  `agentAccounts.*` methods join `manifest.json` in phase 1 with their
  handlers; `sessions.setAgent` gains `account` in phase 2.
- Fixture: the scripted agent says `${session.accountFolder}` back.

Phase 1, first part, as built:

- `agents::application::AgentAccounts` is the registry: `start` seeds each
  agent's `default` and deletes every account folder with no row before the
  gateway serves; `add` makes a folder account's folder before its row
  commits and deletes only its own folder when the row is refused; a retry
  with the same request id answers the first account, checked against what
  the first attempt asked for (kept in its change record), so a rename in
  between does not refuse it and a new label under the old id is refused.
  Every add, rename and default chosen writes one change record (who asked,
  their role and credential, what it was before and after, when) in the
  same transaction as the change; a record that cannot be written rolls the
  change back, so nothing answers success without its record. The command
  runs on a blocking thread that finishes whether or not the caller is still
  connected. Rows are scoped to the
  caller (default plus their own) as an index only: whether a person may
  add, see, rename or choose an account is the Cedar bundle in
  `agents/infrastructure/accounts/cedar` (the owner manages their own;
  anyone sees and chooses `default`; only an admin renames it). A label must
  be free among the person's own rows and the agent's `default`. One person
  adds at most `MAX_OWN_ACCOUNTS`. Writes need `agents.change`, like a
  person's other own settings.
- Adapters: `SqliteAgentAccounts` (the store above, plus the
  `agent_account_changes` record, only ever added to),
  `DiskAccountFolders` (`accounts/<agent>/<id>/`, mode 0700),
  `RandomAccountIds`.
- Wire: `agentAccounts.list`, `add`, `rename`, `setDefault`. `signIn` reads
  `unknown` until the status checks land. `remove`, `signInCommand` and
  `setKey` arrive with admission, launch identity and keys.
- Eval stories in `verification/eval/turns/stories/` (`aacct-add-two-folder-accounts`,
  `aacct-retried-add-is-the-same-account`, `aacct-taken-label-refused`,
  `aacct-stale-rename-refused`, `aacct-accounts-survive-a-gateway-kill`):
  adds, retry, taken label, stale rename, default, and a gateway kill and
  start that keeps the accounts and sweeps a folder with no row.

Phase 1, second part, as built:

- The registry is the `OpeningGate` every agent launch asks
  (`AccountGate`). The gate is asked once per process, not once per open:
  the ACP binding calls its `ProcessAdmission` for each local process it
  spawns, with `turn` for a session's harness and `erase` for the eraser,
  so a harness started again inside one open is admitted again. An open that
  restores a saved context is admitted as `resume`; warm-ups, reads,
  deliveries and app calls are still admitted as `turn` until the
  conversation service names its purpose in phase 2.
- `admit` checks `admissible`, writes the process record and counts the
  lease under one lock (`AtomicLease`). Sign-in is treated as yes until the
  status checks land. The lease is the process's own: it is dropped when the
  SDK's process scope is, after the process has ended or been killed.
- The child is held after fork and before exec: it sends its pid to the
  parent on one close-on-exec pipe and waits on another. The parent records
  that pid as the process group, with the leader's start time, then writes
  one byte to let it run. The spawn call waits for the child's exec, so it
  runs on a thread of its own meanwhile. If the gateway dies first, or the
  record is refused, the release pipe closes unwritten and the child fails
  its start without running its program, so no account process runs that
  its record does not name. Held starts run one at a time from fork to
  exec, so no held child keeps another's release pipe open, and a child
  that is not let run within 30 seconds fails its start too.
- At start, before the folder sweep and before serving, every record another
  gateway run wrote is read. A run id names the boot it ran in, so a record
  from an earlier boot (or an unknown one) is only deleted: nothing it names
  can still run. For a record of this boot, its group is ended (`killpg`,
  `SIGKILL`) when the leader is still there with the recorded start time, or
  when the leader has exited and a member of the group that started at or
  after the leader still runs. A record whose start time could not be read
  ends nothing. Then the record is deleted.
- Not admitted yet: a harness started on another host (it runs with that
  host's own sign-in and `default` only), Codex's own login and limit reads,
  and Antigravity's usage read. Those arrive with the status checks and
  launch identity.
- Eval story `aacct-left-agent-process-ended` (AACCT-008) runs a turn whose
  harness leaves a process behind, checks a record names its running group,
  kills the gateway with `SIGKILL`, and checks that once the gateway serves
  again the group has ended and the old run's records are deleted.

Phase 1, third part (launch on an account), as built:

- Each agent's launch facts name `account_home` (the variable that points it
  at a home of its own: `CLAUDE_CONFIG_DIR`, `CODEX_HOME`) and
  `login_variables` (every variable it takes a sign-in from). A descriptor
  test holds that an agent with an account kind beyond `default` names its
  home, and that every kept, ambient and leased login variable is listed.
- Every added account has a folder, made before its row commits: a folder
  account keeps its login there, an API key account runs with it as an
  empty home.
- `AgentAccounts::launch(agent, id)` answers how a launch runs on an
  account: its kind and folder, refused for an unknown or removing one.
  `account_environment` makes the launch's environment: on `default`
  nothing changes; otherwise every login variable is removed from the
  process and from the kept sign-in, and the home variable names the
  account's folder. A launch on an account is not handed Nessa's stored
  credential, so nothing outranks the account's login.
- `AgentBrief.account` names the account a chat runs on (`None`: `default`).
  The resolver asks the registry before it builds anything, builds the agent
  for that account alone, and launches it under
  `AccountRef::Registered(id)`, which admission then checks for each
  process. Phase 2's `account_for` fills it in; until then every chat is on
  `default`. An API key account's key is read at each start (see the
  fourth part).
- Checked by the stress step `accountLaunch` (now the eval story
  `aacct-folder-and-key-launch-isolation`): Claude on the scripted ACP agent, composed as
  a chat's agent is, runs a turn on a seeded folder account and answers with
  the home it was launched with and the sign-in variables it was handed
  (none), against the same launch on `default` (its own home, the gateway's
  sign-ins). Also a resolver test (an unknown account is refused
  before anything is built), registry tests, and exhaustive tests of
  `account_environment` over every agent and account kind.

Phase 1, fourth part (an API key account's key), as built
(state page `gateway-agent-account-keys`, model `AgentAccountKeys.tla`):

- `agentAccounts.setKey` (grant `agents.change`, Cedar account action
  `signIn`: the owner's own accounts, and the shared `default` for an admin,
  which is then refused as not an `apiKey` account) keeps the key of
  an active `apiKey` account in a Nessa keychain item named for the account:
  the agent's own stored key item with the account id after it
  (`<stage>:claude-api-key-<id>`), in the same service. The gateway writes
  the item itself, so its noninteractive read at each start finds it without
  a prompt. A gateway with no keychain (Linux, Windows today) answers
  `unavailable`. The gateway's vault was not used: it is open
  only while the connection that unlocked it lives, and a chat's agent starts
  when no window is connected.
- The change runs under the registry's change lock, which removal takes too
  (`Locking`); only on an active account at the revision the person read
  (`ActiveOnly`); writes the key before it records the change (`SecretFirst`),
  and puts back the key it found when the record is not written (`Restore`).
  The record (`keySet`) keeps the request id and a fingerprint of the key,
  never the key; a retry with the same request id answers the first result,
  and the same id with another key is refused. The row's `key_set` flag and
  the answer's `keySet` say whether a key is kept.
- A launch on an `apiKey` account is handed `AccountKey`, a credential
  source reading the account's item at each start, as its only sign-in: a
  key set later is the next start's key, a deleted one leaves it none. The read takes the
  registry's change lock (`ReadLocked`), so a chat starting in the middle of
  a key change waits for it to commit or put the old key back, and never
  runs on a key whose change was refused.
- What a launch on an account started with (its key, or the folder's own
  sign-in) goes in the same launch records as a default launch, through the
  gateway credential source's `recording`, so a share's use is asked about
  the credential the chat's agent really runs on.
- Checked by the stress steps `accountLaunch` (Claude on the scripted ACP
  agent is handed `ANTHROPIC_API_KEY` from the account's key, a
  changed key at the next start, none once deleted), the eval story
  `aacct-stale-rename-refused` (a key change at a stale revision is refused
  before any key is read or written, and leaves the row's revision and
  `keySet` unchanged), registry tests with every refusal, the retry, a reused
  id, a key that cannot be written and the put-back, store tests and handler
  tests (a key set is never answered back). A key that is set is checked only
  there, because the eval world's key store is the host's keychain.

Phase 1, fifth part (signing a folder account in), as built:

- `agentAccounts.getSignInCommand {agent, id}` (grant `agents.change`,
  Cedar action `signIn`: the owner's own accounts, and the shared `default`
  for an admin) answers for an active `default` or `folder` account the
  agent's own program, the words after the program in its descriptor's
  `terminal_sign_in` (`codex login`, `claude auth login`), and at most one
  variable: the descriptor's `account_home` as the account's launch sets it.
  For a folder account that is its folder, spelled by `AccountFolders::path`,
  the same call a launch on the account uses; for `default` it is the value
  the gateway's own launch inherits, if any (HOSTRT-010).
- Composition builds the account's launch environment with the launch's own
  steps and asks the agent which provider that launch reaches: Claude's
  `auth status --json` (`authMethod` `third_party` for Bedrock or Vertex) run
  with the resolved program, and for Codex the custom provider selected in the
  account's `config.toml` (HOSTRT-013's reader). A third-party provider is
  refused `agent_signs_in_with_its_provider`; an agent that cannot answer is
  refused `busy`.
- The desktop host runs only an absolute program named as the agent's own
  sign-in, with exactly its sign-in words and at most its home variable, and
  refuses control characters, `\` and `!`, so the POSIX-quoted line means
  the same in any login shell Terminal opens. The host cannot resolve the
  program itself: it trusts the local gateway it is signed in to for the
  path, as it does for every launch.
- The program comes from `AgentPrograms`, which composition answers with
  the program `HostRuntimes` resolved for the agent, the one a chat's agent
  runs. A gateway with no installed program answers `agent_not_installed`. An
  `apiKey` account or an agent with no home variable is refused
  `invalid_request`, one being removed `account_not_active`.
- Only the local gateway builds the registry, so only it answers; the
  desktop runs the command in its own terminal. The sign-in is the person's
  own process and takes no lease; a removal racing it is the case described
  under "Remove" above.
- Checked by registry tests (the command, every refusal), a handler test (the
  answer and its refusals) and the eval story
  `aacct-add-two-folder-accounts` (an API key account is refused). The
  `default` answer and the third-party refusal (HOSTRT-010) are checked by
  the eval story `hostrt-terminal-sign-in`. The answer for a folder account, the installed program with
  `login` and `CODEX_HOME` at the account's folder, is checked by the registry
  test `spec_aacct_001_folder_sign_in_command` with a stand-in program.

Phase 1, sixth part (removing an account), as built (model: the removal
steps of `AgentAccounts.tla` and `Locking` of `AgentAccountKeys.tla`):

- `agentAccounts.delete {agent, id, expectedRevision}` (grant
  `agents.change`, Cedar action `remove`: the owner's own accounts only,
  never `default`) marks the row `removing` at the revision read, under the
  change lock and the lease lock admission reads presence under, and answers
  the account, `removing`, one revision on. A retry on an account being
  removed answers it as it is. Every person's default on it is cleared in
  the same transaction; its label stays taken until the row goes.
- `AgentAccounts::finish_removal` then runs in the background (one per
  account): it asks `IdleHarnesses` to suspend idle harnesses on the account
  (no chat names an added account until phase 2, which wires the
  conversation service in), and asks admission for the logout. Admission
  refuses a logout while any other lease or an unconfirmed older process
  group holds the account (`WaitLeases`), so the removal looks again every
  250 ms until none does.
- A folder account's logout runs the agent's own sign-out
  (`LaunchFacts::terminal_sign_out`: `codex logout`, `claude auth logout`)
  on the account's folder, every login variable removed, in its own process
  group named to the lease, ended after a minute. An API key account, or an
  agent with no installed program, has nothing to sign out (`skipped`). On
  Windows the group is a job object
  ([how a group is held](../state/services/gateway/agent-accounts.md#process-groups-on-windows)).
- The removal then waits again for a sole logout lease, so a sign-out whose
  group may outlive it (its record kept) holds the folder until that group
  is gone.
- Then, under the change lock, the folder, the account's key and the row go;
  the `removed` change record keeps how the logout ended (`done`, `failed`,
  `skipped`), since the answer was sent before it ran. The removed account's
  own path is swept once more. A failed step leaves the row `removing`; the
  next start finds it (`removals_left`) and carries the removal on after the
  start sweep, from its logout.
- Checked by registry tests (the mark, the retry, the refusals, the wait for
  a running lease, one removal per account, the sign-out command, a key
  account's key deleted, a failed sign-out recorded, a removal carried on
  after a restart), a store test (both change records, the label freed, the
  id not reused), a handler test (answered `removing`, then not listed), the
  sign-out runner's own tests, and the eval story
  `aacct-default-not-removable` (a folder account and an API key account with
  no key are removed and the folder is gone; default and a stale revision are
  refused).

Stress steps (one file each in `verification/desktop/scripts/stress-steps/`):
`accountSwitch` (switch between turns,
history carried; a group chat stays on `default`; owner transfer rebinds), `accountSignIn` (Work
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

## Review history

- Round 1 (independent): Nessa's stored credential overriding folder logins,
  Codex key accounts, personal accounts under group chats, removal waiting on
  idle harnesses, harnesses outliving the gateway, a vacuous admission rule,
  non-turn openings, incomplete builder list, switch/fork/profile missing the
  account, an unsound sign-in version, sign-in command path spelling, two key
  writers, remote gateways, a switch offered on the limit row.
- Round 3 (independent): nothing blocking. Admission's "signed in" had no
  single source; owner transfer moves a whole channel; openings while a
  switch is pending; a crash between spawn and the process record; three
  names for presence; the per-person default had no owner; warm-up and the
  descriptor rules; deletion erased one account. The cause was that each
  model restated the registry's facts in its own words. "One account view,
  one admission rule" fixes it; phase 0 brings the three models onto that
  one predicate.
- Round 2 (independent): no durable per-account process record; owner
  transfer; eraser admission and settling on a removed account; two
  authorities for whether a switch happened; folder processes without a
  lease; stamp moves for reasons other than sign-in; eraser and probes
  missing from the builder list; chats on other hosts; key deletion writer;
  next turn racing a suspension. The structural causes were that several
  processes touched an account folder outside one owner, and several paths
  wrote a chat's account. The two rules at the top of "The model" fix both.
