# One set of names for the gateway's API

## User intent

Plugins get the client as `window.nessa`, so the names of its calls become a
promise. Saurav asked for one clean rename before there are plugins by others,
for the word most agent tools use for a chat, and for a plugin-facing part that
changes slowly after that (2026-12-23). This page shows the new names. The part
plugins see comes first, because that is the part we promise.

- The whole table: [`protocol/product/names.json`](../../../protocol/product/names.json),
  with today's name and the new one for every method, event, type, field, error
  code and permission.
- Work: [nessa-agent#2634](https://github.com/nessalabs/nessa-agent/issues/2634).

Nothing is renamed yet. One script renames everything at once, after Saurav has
seen this page. Screens keep the word "chat".

## Four choices, for Saurav

Everything else on this page follows from what you already chose (`session`,
`project`, `turn`) or from one rule for all calls. These four could go either
way. The rename runs with the pick. It is a script, so another answer is a
second run, for as long as no plugin by others exists.

| | Pick | Or | Why the pick |
| --- | --- | --- | --- |
| 1 | A plugin asks for `sessions.read` | `chats.read`, as main has it now | One word in the code. The person still reads "chats" on the setup sheet |
| 2 | `window` and `machines`, for the screen and the computers | `workspace` and `devices`, as main has them | `devices` will mean what is signed in to a Nessa Cloud account |
| 3 | `artifacts.create` saves a new file | `artifacts.save` | `create` makes a new thing everywhere. `save` could also replace one |
| 4 | `records.set` for what a plugin keeps | `plugins.setRecord` | Shorter, and the same word as its right |

## What a plugin can call

A plugin writes `nessa.client.sessions.send(…)`. There are 75 calls, in nine
groups. A method a plugin may call names one right, and the person says yes to
rights. Main has worked that way since 2026-12-23, and this page changes only the
spelling. On this branch our own plugins and examples use 12 of the calls:
`sessions.list`, `sessions.create`, `sessions.fork`, `sessions.send`, `issues.create`, `artifacts.create`, `records.list`, `records.get`, `records.set`, `records.delete`, `window.show`, `connection.getGatewayHealth`.

### Sessions

| Call | What it does | Today | Right |
| --- | --- | --- | --- |
| `sessions.list` | List sessions | `conversation.list` | `sessions.read` |
| `sessions.listAll` | List every session, a page at a time | `conversation.observe` | `sessions.read` |
| `sessions.get` | Read one session as it is now | `conversation.read` | `sessions.read` |
| `sessions.getEarlier` | Read what came before, a stretch at a time | `conversation.readEarlier` | `sessions.read` |
| `sessions.create` | Start a session | `conversation.create` | `sessions.change` |
| `sessions.fork` | Start a session from a copy of another | `conversation.fork` | `sessions.change` |
| `sessions.send` | Send the next message | `conversation.send` | `sessions.change` |
| `sessions.steer` | Send a message into the turn that is running | `conversation.steer` | `sessions.change` |
| `sessions.stopTurn` | Stop a turn | `conversation.stop` | `sessions.change` |
| `sessions.getReceipt` | Learn what became of a request | `conversation.receipt` | `sessions.read` |
| `sessions.getNote` | Learn what became of a note | `conversation.messageStatus` | `sessions.read` |

### Issues

| Call | What it does | Today | Right |
| --- | --- | --- | --- |
| `issues.list` | List issues | `issue.list` | `issues.read` |
| `issues.get` | Read one issue | `issue.read` | `issues.read` |
| `issues.create` | Open an issue | `issue.create` | `issues.change` |

### Artifacts and attached files

| Call | What it does | Today | Right |
| --- | --- | --- | --- |
| `artifacts.list` | List artifacts | `artifact.library` | `artifacts.read` |
| `artifacts.get` | Read what an artifact is | `artifact.get` | `artifacts.read` |
| `artifacts.read` | Read its bytes | `artifact.read` | `artifacts.read` |
| `artifacts.listVersions` | List its versions | `artifact.versions` | `artifacts.read` |
| `artifacts.listComments` | List its comments | `artifact.comments` | `artifacts.read` |
| `artifacts.listReplies` | List the replies to a comment | `artifact.replies` | `artifacts.read` |
| `artifacts.create` | Save a file as a new artifact | `artifact.save` | `artifacts.change` |
| `artifacts.addVersion` | Save a new version | `artifact.revise` | `artifacts.change` |
| `artifacts.addComment` | Comment on it | `artifact.comment` | `artifacts.change` |
| `artifacts.addReply` | Reply to a comment | `artifact.reply` | `artifacts.change` |
| `artifacts.resolveComment` | Mark a comment as settled | `artifact.resolve` | `artifacts.change` |
| `artifacts.delete` | Delete an artifact | `artifact.delete` | `artifacts.change` |
| `sessions.beginAttachmentUpload` | Begin to upload a file for a message | `attachment.begin` | `artifacts.change` |
| `sessions.writeAttachmentUpload` | Send the next bytes of that file | `attachment.write` | `artifacts.change` |

### The plugin's own records

| Call | What it does | Today | Right |
| --- | --- | --- | --- |
| `records.list` | List the plugin's own records | `record.list` | `records.read` |
| `records.get` | Read a record | `record.read` | `records.read` |
| `records.set` | Keep a value at a key | `record.write` | `records.change` |
| `records.delete` | Delete a record | `record.delete` | `records.change` |

### Projects and changed files

| Call | What it does | Today | Right |
| --- | --- | --- | --- |
| `projects.list` | List projects | `channel.list` | `projects.read` |
| `projects.getIcon` | Read a project's icon | `channel.icon` | `projects.read` |
| `projects.listRules` | List a project's rules | `project.rules` | `projects.read` |
| `sessions.listChanges` | List what a session changed in files | `changes.read` | `projects.read` |
| `sessions.readChangeFile` | Read one of those files | `changes.file` | `projects.read` |
| `sessions.getChangeGuide` | Read the guide to a change | `changes.guide.read` | `projects.read` |
| `sessions.setChangeGuide` | Write the guide to a change | `changes.guide.set` | `projects.change` |
| `projects.create` | Make a project | `channel.create` | `projects.change.everywhere` |
| `projects.setCoordinator` | Turn the coordinator on or off | `channel.setCoordinator` | `projects.change` |
| `projects.setDefaults` | Choose what new sessions start with | `channel.setDefaults` | `projects.change` |
| `projects.packFolder` | Pack the project's folder, to take it elsewhere | `channel.folderPack` | `projects.change` |
| `projects.readFolderPack` | Read the packed folder | `channel.folderRead` | `projects.change` |

### The window

| Call | What it does | Today | Right |
| --- | --- | --- | --- |
| `window.get` | Read what is on screen | `workspace.read` | `window.read.everywhere` |
| `window.show` | Show a session in the window | `reference.open` | `window.change` |
| `window.arrange` | Arrange the window | `workspace.arrange` | `window.change.everywhere` |
| `window.closePane` | Close a pane | `workspace.closePane` | `window.change.everywhere` |

### Agents

| Call | What it does | Today | Right |
| --- | --- | --- | --- |
| `agents.list` | List the agents | `agents.list` | `agents.read` |
| `agents.listDetails` | List them with their models and settings | `agents.describe` | `agents.read` |
| `agents.listRuntimes` | List their programs, and which are ready | `agents.runtimeStatus` | `agents.read` |
| `agents.setEnabled` | Turn an agent on or off | `agents.setEnabled` | `agents.change.everywhere` |
| `agents.setLaunchSource` | Choose which program an agent starts from | `agents.setLaunchSource` | `agents.change.everywhere` |
| `agents.setExecutablePath` | Point to a program by path | `agents.setExecutablePath` | `agents.change.everywhere` |
| `agents.setNativeHooks` | Let an agent run its own hooks | `agents.setNativeHooks` | `agents.change.everywhere` |
| `agents.applyLaunchSources` | Restart, so that a choice of program holds | `agents.applyLaunchSources` | `agents.change.everywhere` |
| `agents.checkRuntimes` | Look for the programs again | `agents.recheckRuntimes` | `agents.change.everywhere` |

### Computers and boxes

| Call | What it does | Today | Right |
| --- | --- | --- | --- |
| `connection.getGatewayHealth` | Ask if the gateway is well | `server.health` | `machines.read.everywhere` |
| `connection.getGatewayActivity` | See what runs on it now | `server.activity` | `machines.read.everywhere` |
| `connection.getGatewayReach` | See how it can be reached | `server.reach` | `machines.read.everywhere` |
| `machines.getOverview` | See the computers Nessa runs on | `devices.list` | `machines.read.everywhere` |
| `machines.listRemoteGateways` | List gateways on other computers | `remote.list` | `machines.read.everywhere` |
| `machines.removeRemoteGateway` | Take one off the list | `remote.remove` | `machines.change.everywhere` |
| `machines.getBoxProvider` | Read which cloud makes boxes | `cloud.read` | `machines.read.everywhere` |
| `machines.setBoxProvider` | Choose it | `cloud.choose` | `machines.change.everywhere` |
| `machines.listBoxes` | List cloud boxes | `cloud.boxes.list` | `machines.read.everywhere` |
| `machines.renameBox` | Rename a box | `cloud.boxes.rename` | `machines.change.everywhere` |
| `machines.sleepBox` | Put a box to sleep | `cloud.boxes.sleep` | `machines.change.everywhere` |
| `machines.wakeBox` | Wake it | `cloud.boxes.wake` | `machines.change.everywhere` |
| `machines.deleteBox` | Delete it | `cloud.boxes.delete` | `machines.change.everywhere` |

### Usage and cost limits

| Call | What it does | Today | Right |
| --- | --- | --- | --- |
| `account.getUsageSummary` | Sum tokens and cost | `usage.summary` | `usage.read.everywhere` |
| `account.listUsageModelRequests` | List requests to models | `modelUsage.list` | `usage.read.everywhere` |
| `account.listBudgets` | List cost limits | `budget.list` | `usage.read.everywhere` |
| `account.setBudget` | Set a limit | `budget.set` | `usage.change.everywhere` |
| `account.deleteBudget` | Delete a limit | `budget.remove` | `usage.change.everywhere` |

`window.get` comes with main and has no method on this branch yet. On main the
right to delete an artifact stands at `artifact.unpublish`. The cloud work replaced
that call with `artifact.delete`, so the merge has to move the right there.

The right says what a call touches, and the group says where a program looks for
it. They differ for the gateway's three calls (`connection`), usage (`account`),
and attachments and changes (`sessions`).

A call takes one object. An id says what it is the id of, a guard starts with
`if`, and a list answers `items`:

```ts
const { items, next, more } = await nessa.client.issues.list({ projectId, after })
await nessa.client.sessions.send({ sessionId, turnId, requestId, text, attachments: [], files: [] })
await nessa.client.records.set({ key, json, ifRevision: 4 })
```

How a list goes on still differs from call to call, and a rename can't mend it.
`issues.list` and `records.list` say with `more` whether there is more
now. `sessions.listAll` gives `next` until the end. `sessions.list` stops at 500
and says `complete: false`. Records also answer a `place`, to ask later what has
changed. One rule for all of them is a proposal below.

### What a plugin asks the person for

A right is a group, `read` or `change`, and how far it reaches. Without
`.everywhere` it is the plugin's own work: its project, its sessions, its
records. To change includes to read, and everywhere includes its own. `agents.read`
shows every agent, because an agent belongs to no project.

Main has these rights already. Three groups get another word, and no right allows
more or less than on main:

| Main says | Here |
| --- | --- |
| `chats.read`, `chats.change`, … | `sessions.read`, `sessions.change`, … |
| `workspace.read.everywhere`, `workspace.change`, … | `window.read.everywhere`, `window.change`, … |
| `devices.read.everywhere`, … | `machines.read.everywhere`, … |
| `issues`, `artifacts`, `records`, `usage`, `agents`, `projects`, `everything` | the same |

The fields a plugin's package has them in, `requestedCapabilities` and
`capabilities`, keep their names, as main decided.

### When a call is refused

Nine reasons mean the same for every call: `invalid_request`, `not_allowed`,
`not_signed_in`, `too_large`, `busy`, `unavailable`, `not_supported`,
`revision_moved`, `request_reused`. A call adds its own only when it can say
something more exact, such as `session_not_found`. Today those nine have
83 other spellings. When Nessa can't write down what it is asked to do, the
answer is `audit_unavailable`, because then the caller must look what happened.

A plugin can't follow a session yet: it reads again. Our programs outside Nessa
sign in as the person and may call everything the person may, so what else they
call (`sessions.follow`, `voice.getStatus`) is no plugin call.

## The rest, in one minute

There are 445 methods in 14 client groups:

| Group | What is in it |
| --- | --- |
| `sessions` | sessions, turns, reviews, questions, decisions, attachments, changes |
| `projects` | projects, their rules and reply styles |
| `artifacts` | artifacts and folders |
| `issues` | issues, issue providers, GitHub |
| `agents` | the coding agents and their accounts |
| `plugins` | plugins, MCP servers and MCP apps |
| `records` | what a plugin keeps for itself |
| `machines` | computers, cloud boxes, phones, pairing, other gateways |
| `organization` | people, groups, invites, credentials, agent profiles, connectors |
| `sharing` | shares, share offers, guests, what paired devices may reach |
| `account` | budgets, usage, model keys, the vault |
| `window` | the desktop window, terminals, previews |
| `voice` | voice calls |
| `cloud` | the Nessa Cloud connection, pages, docs, copies, webhooks, the account key |

Signing in and the gateway's own health are in a fifteenth, `connection`. A
program rarely calls it, because the client signs in by itself.

The name on the wire has the thing first: `groups.rename`. The client puts it in
its group: `organization.renameGroup`. The second follows from the first by one
rule, so nobody chooses it.

### The words

| Verb | Means, everywhere |
| --- | --- |
| `get`, `list` | Read one thing. Read many, answered as `items`. |
| `read`, `write` | A range of bytes, for what is too large for one answer or request. |
| `create`, `add` | Make a new thing. Put something on a list. |
| `set`, `update` | Replace one setting, or switch one thing on or off. Change the fields that are named. |
| `save` | Create it, or replace the one that is there. |
| `delete` | End the thing. It is gone. |
| `remove` | Take it off a list. The thing itself may go on. |
| `revoke` | Take back access. |
| `follow`, `unfollow` | Be told of every change from now on. Stop. |
| `stop`, `cancel`, `close` | End work that runs. Give up something asked. End something open and keep what it made. |

`names.json` explains the others. A name with a word that isn't there is refused.

| Everywhere | Is called |
| --- | --- |
| Ids | `sessionId`, `projectId`, `turnId`, `issueId`: the thing, then `Id` |
| A guard against an old copy | `ifRevision`, with the `revision` that was read. Another guard is `if` and what it guards: `ifName`, `ifDraft` |
| A request | `requestId` is this call's own id. `ofRequestId` names an earlier one, as when a receipt is read |
| Two counts that differ | `revision` counts changes. `version` names one saved state of a file |
| Pages of a list | `after` and `limit` in, `items` and `next` out |
| Where a change stands, to follow on from | `place` |
| A moment | `…AtMs` or `…AtSeconds`, because today both units are called `…At` |

A read that goes back in time keeps `before`, next to `after`.

### Session means one thing

`session` is a piece of work with an agent. Today it also means being signed in,
the bond with an MCP server, the open vault, and what an agent program keeps
for itself. Each gets a name of its own:

| Today | New |
| --- | --- |
| `session.authenticate`, `session.refresh`, `auth.session` | `connection.authenticate`, `connection.refresh`, `connection.get` |
| `session.challenge`, `session.terminated` (events) | `connection.challenged`, `connection.ended` |
| the address `/session` | `/connection` |
| `org.attestSession` | `organization.attestGuest` |
| `vault_session_closed`, `vault_session_owned` | `vault_connection_closed`, `vault_held_elsewhere` |
| `mcp_session_unavailable` | `mcp_server_unavailable` |
| `policyCloseSession` | `policyCloseAgentSession` |

A name that says `session` before and after the rename is refused by the check,
unless `keptSessionWords` in the table says why it was right already.

### One thing with two names

| Two names today | One name |
| --- | --- |
| conversation, chat, thread | session |
| channel, project | project |
| execution, turn | turn |
| app (installed), plugin | plugin. An app an MCP server shows is an `mcpApp`, and a page's kind stays `app` |
| subscribe, observe, follow | follow. `peer.follow` was something else and is `peerGateways.setCopied` |
| `cloud.*` for boxes, `nessaCloud.*` | boxes, cloud |
| `conversation.share`, `share.*` | grants (to a paired device), shares (to a person) |
| `directory.*` for people, and for folders | `enterprise.searchPeople`, `folderGrants` |
| expectedRevision, baseRev, version, expectedChange | ifRevision |
| cursor, before, after | after, and `next` in the answer |
| mimeType, mediaType | mediaType |

### Permissions

A credential's permission is spelled the way a plugin's right is, `<what>.read`
or `<what>.change`, and `<what>.manage` for what only an admin does. The what is
the word the plugin's right has for the same call. So `sessions.change` means one
thing in a credential, in a plugin's request and in our policy (Cedar). There are
46, and `names.json` lists them. Four have another word,
because the policy already tells them apart:

- `sessions.history` reads stored records, transcripts and attachments.
- `pages.publish` and `pages.share` are apart from `pages.read`.
- `organization.visit` signs what a visitor shows to another gateway.

Three differences between a credential and a plugin stay as they are:

- A plugin's `change` includes `read`. A credential holds each by itself.
- A plugin may ask for some of what only an admin's credential does. Setting a cost
  limit needs `usage.manage` from a credential and `usage.change.everywhere` from
  a plugin.
- Reading a packed project folder needs `projects.read` from a credential, and
  `projects.change` from a plugin. `rightsApart` in the table lists such calls.

No credential can do more after the rename. Each new permission stands for one
decision of today's policy: the same grant, the same conditions, the same
exceptions. One can do less: the list of people in an enterprise goes with the
other reads of the organization, so a credential given only
`conversation.read`, such as an integration's, no longer has it.

Two rules stay beside the permissions, because they decide more than a name can:

- A paired gateway holds `sessions.history` and the other names for what
  `conversation.read` gives today. Inside what it was granted, a rule of its own
  lets it read and use sessions with that. It never gets `sessions.read`.
  `paired` lists the 11 reads and 11 commands.
- Some calls ask the policy a second question, most often whether the owner's
  own window is asking. `secondChecks` lists them by the file that asks. Calls
  that reach an issue provider also ask for `issues.manage`.

## Proposals, not part of the rename

Each changes what a call does, so it needs its own yes.

- **Two calls that could be one.** `sessions.listAll` into `sessions.list`, once
  the list has pages. `sessions.steer` into `sessions.send` with a mode.
  `artifacts.createBlank` into `artifacts.create`. `agents.listDetails` into
  `agents.list`. `boat.*` and `agent37.*` into one set for any provider of boxes.
  `copies.list`, `find`, `read` and `setArtifact` into `artifacts`.
- **One way to go on in a list.** `next` only when there is more, everywhere, and
  pages for `sessions.list`.
- **A plugin can ask after a note but can't leave one.** Take `sessions.getNote`
  off its list, or give it `sessions.addNote`.
- **Nobody calls them.** `artifacts.listSessions` and `folders.move`.
  `plugins.setVersionApproved` and `plugins.setSourceBlocked` have no screen
  yet, but an agent can reach them. `accountKey.listUnlocks` is new and waits
  for its screen.

## Names that will move again before the rename

Other pieces of this work replace these calls, so their names here only hold
the place. `moving` in `names.json` lists them.

- **Following.** Each thing keeps its own call, such as `sessions.follow`. The
  rest becomes one `follows.stop` and two events, `follows.changed` and
  `follows.ended`. All `unfollow` calls, `grants.getFollowPage` and
  ten events go. `issues.listChildren` stays as a plain read.
- **Devices.** `devices` will mean the computers and phones signed in to a
  person's Nessa Cloud account. It takes in `copies.listComputers`,
  `accountKey.listDevices` and `accountKey.removeDevice`. Approving a new device
  stays with the account key. The machines area doesn't use the word.

- **What main brings.** `comingMethods` holds rows for `workspace.read` and the
  thirteen `compute.*` calls. When main is merged, the check asks to move each
  to `methods` and to compare every right with the one main declares. Four `compute` lists
  then answer `items`, and main's type `AppRight` is `PluginRight`. A method
  nobody has named yet fails the check with its name. `window.openTab` goes then,
  because on main a page opens its own tabs through `window.nessa`.

## What the rename script can't do alone

- **Permissions** need new policy text and new rows in the policy's own tests.
  Splitting `conversation.write` into 17 permissions is a change of code.
- **Rights that are already stored.** An installed plugin's package, what the person
  turned off, and credentials in use hold today's words. A credential with an old
  word admits nothing. The three new words need what main's own change needed: the
  packages change, so a team approves them again, and a plugin that runs its own
  program is given access again.
- **`…AtMs` and `…AtSeconds`** come from each field's description. Whoever runs
  the script checks them against the code that fills the field.
- **Shared refusals** merge codes. A screen that tells two of them apart needs
  the detail that says which. `temporarily_unavailable` becomes `busy`; where it
  is said for something that is down, the code has to say `unavailable` first.
- **Codes and one event the contract doesn't declare.** The gateway pushes
  `browser.agent`, and answers codes such as `terminal_limit`, which no list in
  the schema has. They get a row here when the contract declares them.
- **After the rename** today's names are gone, so the tables of old names go
  too. The nouns, verbs, permissions and their checks stay, for the next method.

## Requirements

- **NAMES-001**: The table has one row for each method and event the contract has, and every type, field, error code and value it renames is in the schema.
  Required scenarios: table-as-it-is, row-missing, row-left-over, coming
- **NAMES-002**: No two methods, client calls, events, types, fields of one type, or error codes get the same new name, unless the table lists them as merged.
  Required scenarios: one-name-twice, listed-merge
- **NAMES-003**: A new name is a listed noun and a listed verb. Its area and its client call follow from it. What is called `list` answers `items`. No retired word is left, and a guard, a page and a moment are spelled one way.
  Required scenarios: unknown-words, area-and-client, client-calls, list-answers-items, retired-words, one-spelling, earlier-request
- **NAMES-004**: A method has one permission, about the thing it touches and what it does to it. Each permission stands for one decision of today's policy, so no credential can do more, except where the table says a holder loses it. The policy's other actions, what a paired gateway reaches and every second question to the policy are listed.
  Required scenarios: right-fits, no-wider-holder, policy-actions, reading-policies
- **NAMES-005**: A plugin's right for a method is the one the manifest declares, with the group's new word, once the manifest declares rights. A right and the method's permission name one group. Every method our own plugins and examples call is marked with who calls it, and a plugin page calls only what plugins may.
  Required scenarios: plugin-rights, own-callers, reading-sources
- **NAMES-006**: Nothing that says `session` today for another reason than a piece of work with an agent still says it after the rename.
  Required scenarios: two-sessions

## Verification

All six: `scripts/product-protocol/names.test.mjs`, which holds the table against
the manifest, the schema, the Cedar policy and
the sources of our plugins. It runs with `pnpm protocol:check`. Each rule's tests
break the real table and expect it to be found. The check can't judge meaning:
that a code merged into `unavailable` really means that, or that a name fits what
the method does, is for the people who review a row.
