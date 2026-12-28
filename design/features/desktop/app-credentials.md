# What an installed app signs in as, and what it may do

## User intent

The owner installs an app and issues it a credential. The app signs in as
itself, not as the owner, with exactly the capabilities its package asked
for. It sees, makes and runs only its own chats, never the owner's or another
app's, and everything outside its capabilities is refused and on record. The
owner sees what it keeps and runs, and can stop it, revoke it or uninstall
it; uninstalling takes its credential, its session and its chats with it.

Sources, each quoted where a rule below rests on it:

- [What an installed app owns](../../../docs/design/app-resources.md): "It
  signs in as a principal of its own, `app:<hash of owner, organization,
  audience, app>`"; "One live credential per app, holding exactly the
  capabilities its package requested and the owner approved at install";
  "`sessions.create` from the app's session makes one owned by its
  principal. The owner's list never shows it, and another app cannot find
  it"; "An app's conversation starts in `auto`. It may never ask for
  `full`"; "Everything else is `not_allowed`"; "**Stop** (`plugins.stopSessions`) closes
  every conversation the app has at work [...] The app keeps its
  credential"; "**Revoke** (`plugins.revokeCredentials`) ends its credential, so
  its session is closed at its next request. Then it fences the app [...]
  and stops what it left running"; "**Uninstall** (`plugins.uninstall`) revokes
  and fences, then deletes every conversation the app kept [...] The same
  app installed again starts with nothing"; "Each is recorded in the apps
  audit (`conversations/audit/apps`) as done (`stopped` or `erased`)".
- [Count what an installed app keeps and runs](../../../docs/state/services/gateway/app-principal-gate.md)
  and [End an installed app's work](../../../docs/state/services/gateway/app-principal-teardown.md).

## Observations and assumptions

- The stories install the gateway's starter package with its requested
  capabilities changed, as Settings does once its dialog is answered Install,
  and connect the app with `@nessa/client` using the issued credential.
- A long turn is the mock agent's `wait-cancel` step, queued before each
  send; a reply is its default. A story acts on a long turn (Stop, revoke)
  only once the mock's frames show it received that prompt; the mock takes
  its queued turn a moment after, which the stories accept.
- The app's limits (`app_use.limits`: 10,000 kept, 32 running) are held by
  the Cedar policy tests, not here; a story only shows that three runs at
  once are not held back.
- What the apps audit and the session journal hold is read from their files
  under the gateway's namespace.
- The agent is the mock Claude on `claude-sonnet-5`. An app's chat starts in
  Auto, and on Linux, where the pr tier runs, only `claude-sonnet-5` and
  Codex's `gpt-6-astra` offer Auto (nessa-sdk `approval_modes`); the mock
  Codex offers `gpt-5.6-terra` and `gpt-5.6-luna`, so an app's chat on it is
  refused `approval_mode_unavailable`.

## Requirements

- **APPCRED-001**: An installed app's credential holds exactly the capabilities its package requested, in the gateway's fixed order, its issue is in the apps audit, and the app signs in as an `app:` principal of its own.
  Required scenarios: exact-capabilities
- **APPCRED-002**: An app lists, reads and acts on only its own chats: the owner's chat is refused to it as a read is, its own chat starts in `auto` and never `full` and the owner's list does not show it, and one app neither lists another's chats nor creates without the capability.
  Required scenarios: owners-chats-refused, own-chat-in-auto, apps-isolated
- **APPCRED-003**: A method outside an app's capabilities is refused `not_allowed` and recorded as denied in the session journal.
  Required scenarios: outside-capabilities-forbidden
- **APPCRED-004**: The owner sees how many chats an app keeps and runs; Stop ends its runs and keeps its chats; Revoke closes its session and stops its runs, on record; Uninstall also ends its sign-in and erases its chats, on record, so the app installed again starts with none.
  Required scenarios: stop-ends-runs, revoke-stops-runs, uninstall-erases

## Plan

- [x] `eval` Stories `verification/eval/desktop/stories/app-*.ts` on a local
  world with the mock Claude. They replace the stress step `appCredentials`.

## Verification

- `verification/eval/desktop/stories/app-credential-exact.ts`
- `verification/eval/desktop/stories/app-owner-chats-refused.ts`
- `verification/eval/desktop/stories/app-own-chat.ts`
- `verification/eval/desktop/stories/app-apps-isolated.ts`
- `verification/eval/desktop/stories/app-outside-capabilities.ts`
- `verification/eval/desktop/stories/app-stop.ts`
- `verification/eval/desktop/stories/app-revoke.ts`
- `verification/eval/desktop/stories/app-uninstall.ts`
