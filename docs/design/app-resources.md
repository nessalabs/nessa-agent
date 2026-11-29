# What an installed app owns, and what it may use

An installed app signs in with a credential the owner issued it
(`apps.issueCredential`). It signs in as a principal of its own,
`app:<hash of owner, organization, audience, app>`. That principal is the
boundary: whatever the app makes is owned by it, and the access policy lets a
principal reach only what it owns. This page says which resources that covers
in the first release, what an app may only use and never own, and how the
owner sees and ends what it does.

## Owned by the app

| Resource | How it is the app's | What the owner can do |
| --- | --- | --- |
| Conversations | `conversation.create` from the app's session makes one owned by its principal. The owner's list never shows it, and another app cannot find it. | `apps.installed` counts each app's conversations and how many are running. `apps.stop` stops the running ones. Revoking stops them, and uninstalling deletes them. |
| Turns and their history | They live in the app's conversations, so they are owned by the app too. Each command records the app's principal, and the owner's credential when the owner stopped or deleted it. | The same as for conversations. |
| Its credential | One live credential per app, holding exactly the capabilities its package requested and the owner approved at install. | Revoke it (`apps.revokeCredentials`). Uninstall revokes it first. |

## Used, never owned

These stay the owner's. An app reaches them only through its own
conversations, and only as policy allows:

- **Configured agents and models.** An app's conversation runs on an agent
  the owner configured. It may name one when it creates a conversation.
- **Approval modes.** An app's conversation starts in `auto`. It may never
  ask for `full`, because an app cannot answer a review (`app_call.shape`).
- **Channels and environments.** These are the owner's. An app may not name
  one (`app_call.shape`).
- **Files and uploads on this computer.** An app may not link them to a
  message (`app_call.shape`).

## Not reachable in the first release

An app's session is served only the conversation methods its capabilities
name (`APP_METHODS` in `crates/nessa-gateway/src/product/app_session.rs`).
Everything else is `forbidden`: terminals, windows, settings, credentials,
notices, MCP connectors, workspaces, cloud boxes, timers and webhooks. None of
these is app-owned by default. Giving an app one later is a new capability
the owner approves, with its own policy, never a side effect of another.

## Limits

One runaway app cannot crowd out the owner or another app. The defaults are
high, so they stop a runaway rather than ration ordinary use. Cedar holds
them (`app_use.limits`), so tightening one is a policy change, and the
gateway counts the app's own conversations for each call that could add to
them:

- An app keeps at most **10,000** conversations. One more
  `conversation.create` is refused `app_limit_reached` until it deletes one.
- At most **32** of them run at a time. A send or steer that would start a
  33rd run is refused `app_limit_reached` until one ends. A call that starts
  no run, such as a send to a conversation already running, is not held back.

## Stopping and teardown

```mermaid
sequenceDiagram
    actor Owner
    participant S as Settings
    participant G as Gateway
    participant C as App's conversations
    Owner->>S: Stop
    S->>G: apps.stop
    G->>C: stop each running turn, as the app
    G-->>S: stopped N
    Owner->>S: Uninstall
    S->>G: apps.uninstall
    G->>G: revoke the app's credential
    G->>C: delete each conversation, as the app
    G->>G: remove the package
    G-->>S: removed
```

- **Stop** (`apps.stop`) ends every running turn the app started. Each ends
  stopped, as when Stop is pressed in it. The app keeps its credential.
- **Revoke** (`apps.revokeCredentials`) ends its credential, so its session
  is closed at its next request. Then it stops what the app left running, so
  nothing it started goes on.
- **Uninstall** (`apps.uninstall`) revokes, then deletes every conversation
  the app kept, then removes its package. If its conversations cannot be
  deleted, it stays installed and the owner asks again. The same app
  installed again starts with nothing.

Each of these is recorded in the apps audit (`conversations/audit/apps`),
with how many it stopped or deleted. A stop or a delete counts as done only
once the turn has ended or the conversation is gone. One that fails partway,
or whose record is refused, keeps what it did under the owner's request,
and the owner's retry finishes it and records it whole. That progress is
held in memory, so a gateway restart in between loses the count, but not
the conversations' own history of who stopped them.
