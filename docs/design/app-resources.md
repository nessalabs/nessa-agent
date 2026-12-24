# What an installed app owns, and what it may use

An installed app signs in with a credential the owner issued it
(`plugins.issueCredential`). It signs in as a principal of its own,
`app:<hash of owner, organization, audience, app>`. That principal is the
boundary: whatever the app makes is owned by it, and the access policy lets a
principal reach only what it owns. This page says which resources that covers
in the first release, what an app may only use and never own, and how the
owner sees and ends what it does.

## Owned by the app

| Resource | How it is the app's | What the owner can do |
| --- | --- | --- |
| Conversations | `sessions.create` from the app's session makes one owned by its principal. The owner's list never shows it, and another app cannot find it. | `plugins.list` counts each app's conversations and how many are running. `plugins.stopSessions` stops the running ones. Revoking stops them, and uninstalling deletes them. |
| Turns and their history | They live in the app's conversations, so they are owned by the app too. Each command records the app's principal, and the owner's credential when the owner stopped or deleted it. | The same as for conversations. |
| Its records | JSON values under keys, kept with the installed package ([plugin records](../../design/features/gateway/plugin-records.md)). Its page reads and writes them with `records.change` left on (`records.read` only reads), and so do agents in chats made for it. No other app's page or agent reaches them. | Turn `records.change` off, which keeps them and refuses every call. Uninstalling deletes them with the package. |
| Its credential | One live credential per app, holding exactly the rights its package requested and the owner approved at install. | Revoke it (`plugins.revokeCredentials`). Uninstall revokes it first. |

## Used, never owned

These stay the owner's. An app reaches them only through its own
conversations, and only as policy allows:

- **Configured agents and models.** An app's conversation runs on an agent
  the owner configured. It may name one when it creates a conversation. It sees
  them with `agents.read`, and changes them only with
  `agents.change.everywhere`, never their accounts or keys.
- **Approval modes.** An app's conversation starts in `auto`. It may
  ask for `full` only with `sessions.change.everywhere`, because an app cannot
  answer a review (`app_call.shape`).
- **Projects and environments.** These are the owner's. An app names a project
  other than its own only with a right that reaches everywhere
  (`app_call.right`), and never an environment (`app_call.shape`). It sees its
  own project with `projects.read` and changes its settings with
  `projects.change`.
- **Files and uploads on this computer.** An app may not link them to a
  message (`app_call.shape`).
- **Agent leads.** An app may open an issue with an agent lead only in its
  own project, and only with `issues.change` and `sessions.change` left on (`app_call.shape`,
  `startLead`). The issue names the app and the person it acts for. The
  lead is a chat in the app's project like any other the app starts there:
  the person owns it, and it goes with the project at uninstall.
- **Saved artifacts.** An app may save a small text file (markdown or plain,
  at most 8 KiB, so one request fits one frame) only in its own project, and only with
  `artifacts.change` left on (`artifacts.create`, `app_call.right`). Each save
  starts a chat there, the person's and made for the app like the lead, and
  records the file as version 1 of a new artifact. The record's actor is the
  person the app acts for, with the app's id beside it
  (`ArtifactSource::App`); its bytes are kept as that person's upload.

## Not reachable in the first release

An app's session is served only the methods its rights name, and only a method
the Product manifest gives a `right`
([rights by group](../../design/features/gateway/plugin-rights.md)).
Everything else is `not_allowed`: terminals, windows, settings, credentials,
notices, MCP connectors, workspaces, cloud boxes, timers and webhooks. None of
these is app-owned by default. Giving an app one later is a `right` on the
method in the manifest, which the owner approves, never a side effect of
another.

## Limits

One runaway app cannot crowd out the owner or another app. The defaults are
high, so they stop a runaway rather than ration ordinary use. Cedar holds
them (`app_use.limits`), so tightening one is a policy change. The
conversation service asks where a create or a send takes effect, once a
replay of a call that already took effect has been answered:

- An app keeps at most **10,000** conversations. One more
  `sessions.create` is refused `plugin_limit_reached` until it deletes one.
- At most **32** of them run at a time. A send or steer that would start a
  33rd run is refused `plugin_limit_reached` until one ends. A call that starts
  no run, such as a send to a conversation already running, is not held back.

```text
create / send (not a replay) ──▶ an app's principal? ── no ──▶ go on
    └─ yes ─▶ take the app's gate, held until the create or send has landed
              fenced? ──────────────────────────────── yes ─▶ revoked
              a message to a chat already at work? ── yes ─▶ go on, nothing spent
              Cedar appCredential.use(kept, running) ─ no ──▶ plugin_limit_reached
              go on, counted kept or running from now
```

The gate is the one place that knows what an app has at work: a
conversation joins it as its work is admitted, and leaves only once it has
no work left: its agent shows nothing unsettled, it owes no turn under its
unfinished mark, and no detached command of its runs. One app's creates and
sends wait for each other, and so do the owner's calls about that app;
another app's never do. What it keeps is every record of the app's without a
tombstone, listed by the catalogue or not. The specs are
[Count what an installed app keeps and runs](../state/services/gateway/app-principal-gate.md)
and
[End an installed app's work](../state/services/gateway/app-principal-teardown.md).

## Stopping and teardown

```mermaid
sequenceDiagram
    actor Owner
    participant S as Settings
    participant G as Gateway
    participant C as Conversation service
    Owner->>S: Stop
    S->>G: plugins.stopSessions
    G->>C: stop_principal, as the app
    C-->>G: stopped N, each settled
    Owner->>S: Uninstall
    S->>G: plugins.uninstall
    G->>G: revoke the app's credential
    G->>C: fence_principal (waits for any admitted call to land)
    G->>C: delete_principal, as the app
    G->>G: remove the package
    G-->>S: removed
```

- **Stop** (`plugins.stopSessions`) closes every conversation the app has at work. A
  message on its way finishes landing first and settles on the stopped
  agent, and what was queued goes with it. The app keeps its credential.
- **Revoke** (`plugins.revokeCredentials`) ends its credential, so its session
  is closed at its next request. Then it fences the app, so nothing more of
  it is admitted, and stops what it left running.
- **Uninstall** (`plugins.uninstall`) revokes and fences, then deletes every
  conversation the app kept, then removes its package. A conversation is
  deleted once its tombstone is written: from then on it is gone to every
  command, and the service finishes its erasure itself. If its conversations
  cannot be deleted, it stays installed and the owner asks again. The same
  app installed again starts with nothing.

Each of these steps is the conversation service's own. The gateway keeps no
count, ledger or retry state of them. A retry simply asks again: a stop finds
nothing more running, a delete finds nothing more kept. Each is recorded in
the apps audit (`conversations/audit/apps`) as done (`stopped` or `erased`),
once it is. The fence lives in memory until a new credential is issued; a
gateway restart drops it, and the revoked credential then refuses the app
on its own.
