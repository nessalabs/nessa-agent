# Several accounts per agent

## User intent

A person can keep more than one Claude or Codex account (a personal
subscription and a work one), name them, pick one per chat, sign each in
through the agent's own login, and move a chat to another account between
turns. A turn never silently runs on an account the person did not choose.
The source is [several accounts per agent](../../../docs/design/agent-accounts.md)
(Saurav, 2026-12-07; nessa-agent#1910), with the state pages
[agent accounts](../../../docs/state/services/gateway/agent-accounts.md),
[account keys](../../../docs/state/services/gateway/agent-account-keys.md),
[account sign-in](../../../docs/state/services/gateway/agent-account-sign-in.md) and
[a chat's account](../../../docs/state/services/gateway/conversation-account.md):

- Every agent has a `default` account that is today's behaviour, always
  exists and cannot be removed. A folder account gets a private folder Nessa
  makes; a Claude API key account keeps its key in the Nessa keychain.
- Labels are unique per agent and owner; a retried add answers the same
  account; a rename or key change at a revision the person did not see is
  refused.
- A launch on a folder account runs in that account's folder and is handed
  none of the gateway's own sign-ins; a launch on an API key account is handed
  that key alone, read at each start.
- A person may use `default` and their own accounts; a group only `default`.
- A chat's account changes only between turns, through the same switch as an
  agent change; a chat on a removed or signed-out account refuses its next
  opening before anything runs.
- A usage limit names the account that hit it; Nessa never moves a chat to
  another account for the person.

## Observations and assumptions

- Phase 1 covers Claude and Codex; OpenCode and Kiro accounts come later
  (design, "Phases").
- Signing a folder account in runs the agent's own login in the person's
  Terminal; the suite signs mock agents in by writing the mock's login marker
  into the folder (mock-agents never replaces a real vendor login).

## Requirements

- **AACCT-001**: Every agent lists its default account; added folder accounts each get a private folder and a sign-in command for that folder; a retried add answers the same account even after a rename; a reused add id with another label and a taken label are refused.
  Required scenarios: add-two-folder-accounts, retried-add-is-the-same-account, taken-label-refused, folder-sign-in-command
  Tier: pr
- **AACCT-002**: A rename or key change at a stale revision is refused; a default set for an agent is listed and used by the next new chat; a key is never answered back; accounts and defaults are the same after the gateway is killed and started again.
  Required scenarios: stale-rename-refused, default-used-by-new-chat, accounts-survive-a-gateway-kill
  Tier: pr
- **AACCT-003**: A turn on a folder account runs in that account's folder and is handed none of the gateway's own sign-ins, while one on `default` runs in the agent's own home; a turn on an API key account is handed that account's key alone, read at each start, so a key set or deleted between two starts reaches the second. The launch environment rule itself is AGENT-005's.
  Required scenarios: folder-account-turn-is-isolated, key-read-at-each-start
  Tier: merge
- **AACCT-004**: A chat moved to another account changes only between turns, its next turn runs on the new account with the earlier turns handed over, and the account is never changed by Nessa on its own, not even at a usage limit.
  Required scenarios: switch-account-between-turns, usage-limit-names-the-account
  Tier: merge
- **AACCT-005**: Removing an account deletes its folder and key, and its chats refuse their next opening before anything runs and offer another account; `default` cannot be removed.
  Required scenarios: removed-account-chat-refused, default-not-removable
  Tier: merge
- **AACCT-006**: A person may run their chats on `default` and on their own accounts only; a group-owned chat runs only on `default`.
  Required scenarios: own-accounts-only, group-chat-on-default
  Tier: pr
- **AACCT-007**: A person adds, sees, renames, makes default, signs in to and removes only their own accounts; everyone sees and may choose the shared `default`, only an admin renames it, and a caller who is no longer active is refused everything.
  Required scenarios: manage-own-accounts-only
  Tier: pr
- **AACCT-008**: An agent process that a killed gateway left running is ended before the gateway serves again, and that run's process records are deleted.
  Required scenarios: left-agent-process-ended
  Tier: pr
- **AACCT-009**: What an account's process started and left running is ended when that process's opening ends, and the account's sign-out waits for it, on macOS, Linux and Windows alike.
  Required scenarios: what-a-process-left-behind-is-ended
  Tier: pr

## Divergence rows

Rows of the agent account management policy (`policies.cedar` in the gateway's
accounts) where the intent and the code may differ, for Saurav to sign. The
table test over the policy string, with every `@id` policy mutated, is
`spec_aacct_007_manage_own_accounts_only` (AACCT-007).

| Row | Principal | Action | Resource | Context | Intent says | Code says | Source | Signed |
|---|---|---|---|---|---|---|---|---|
| D1 | an admin | rename | the shared `default` account | active | the design says `default` "can be renamed" and names no one | only an admin renames it; a member is refused (`agent-account.shared-default-admin`) | design, "Agent account" | |
| D2 | an admin | signIn | the shared `default` account | active | HOSTRT-010 offers Terminal sign-in for the default account and names no one | only an admin signs it in; a member is refused (`agent-account.shared-default-admin`); `setKey` shares the action and still refuses `default` as not an API key account | HOSTRT-010 | |

## Plan

- [x] `windows` A job object for every agent process and sign-out on Windows (`nessa_processes::jobs`), and the sign-out turned on there (#1965).
- [ ] `cedar` A `from_sources` constructor for the agent account policy evaluator, table tests with every `@id` mutated, divergence rows.
- [ ] `stories` Stories for AACCT-001 to AACCT-006; the registry ones (AACCT-001, AACCT-002, AACCT-005's default) first.
- [x] `delete` The old step agentAccounts, with its receipt.
- [ ] `delete` The old step accountLaunch, with its receipt.
- [ ] `stories` Window stories for Settings › Connections › Accounts (add, rename, remove through the window); the account stories drive the app's own client today, as the old step did.
