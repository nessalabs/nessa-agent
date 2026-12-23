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

## What a plugin can call

All 21 calls. The last column says which of our own plugins and examples use
the call today.

| Call | What it does | Today | Used by |
| --- | --- | --- | --- |
| `sessions.list` | List sessions | `conversation.list` | outside-dashboard, student-workspace |
| `sessions.listAll` | List every session, a page at a time | `conversation.observe` | |
| `sessions.get` | Read one session as it is now | `conversation.read` | |
| `sessions.getEarlier` | Read what came before, a stretch at a time | `conversation.readEarlier` | |
| `sessions.create` | Start a session | `conversation.create` | experiments, product-client |
| `sessions.fork` | Start a session from a copy of another | `conversation.fork` | side-chat |
| `sessions.send` | Send the next message | `conversation.send` | experiments, product-client |
| `sessions.steer` | Send a message into the turn that is running | `conversation.steer` | |
| `sessions.stopTurn` | Stop a turn | `conversation.stop` | |
| `sessions.getReceipt` | Learn what became of a request | `conversation.receipt` | |
| `sessions.getNote` | Learn what became of a note | `conversation.messageStatus` | |
| `issues.create` | Open an issue | `issue.create` | student-workspace |
| `issues.list` | List issues | `issue.list` | |
| `issues.get` | Read one issue | `issue.read` | |
| `artifacts.create` | Save a file as a new artifact | `artifact.save` | student-workspace |
| `plugins.listRecords` | List the plugin's own records | `record.list` | experiments |
| `plugins.getRecord` | Read a record | `record.read` | experiments |
| `plugins.setRecord` | Keep a value at a key | `record.write` | experiments |
| `plugins.deleteRecord` | Delete a record | `record.delete` | experiments |
| `window.openTab` | Open a tab beside the plugin | `tab.open` | |
| `window.show` | Show a session in the window | `reference.open` | experiments, side-chat |

A call takes one object. An id says what it is the id of, a guard starts with
`if`, and a list answers `items`:

```ts
const { items, next, more } = await nessa.issues.list({ projectId, after })
await nessa.sessions.send({ sessionId, turnId, requestId, text, attachments: [], files: [] })
await nessa.plugins.setRecord({ key, json, ifRevision: 4 })
```

How a list goes on still differs from call to call, and a rename can't mend it.
`issues.list` and `plugins.listRecords` say with `more` whether there is more
now. `sessions.listAll` gives `next` until the end. `sessions.list` stops at 500
and says `complete: false`. Records also answer a `place`, to ask later what has
changed. One rule for all of them is a proposal below.

### What a plugin asks the person for

A plugin asks in the same words as everything else in Nessa, `<what>:read` or
`<what>:write`. Twelve permissions replace fourteen.

| The plugin asks for | What the person allows | Today |
| --- | --- | --- |
| `sessions:read` | Read its own sessions and those of its project | `list`, `read`, `subscribe` |
| `sessions:write` | Start sessions, send to its own and stop them | `create`, `send`, `stop` |
| `allSessions:read` | The same reading, in every session of the person | `readOthers` |
| `allSessions:write` | The same changes in every session of the person, those with full access to the computer included. Start sessions in any project and with full access. With `allSessions:read`, copy one with `sessions.fork` | `allChats`, which gives both |
| `issues:read`, `issues:write` | Issues of its own project | `issues` |
| `allIssues:read`, `allIssues:write` | With the two above: issues of every project | `allIssues`, together with `issues` |
| `artifacts:write` | Save artifacts under the plugin's name | `artifacts` |
| `records:read`, `records:write` | Keep its own records | `records` |
| `tabs:write` | Open tabs, and show a session in the window | `tabs` |

**This part is more than a rename, and it is a choice to make:**

- Three permissions become one, twice. A plugin that may only start sessions
  today could also send to them and stop them, and one that may only list its
  sessions could also read them. So every installed plugin asks the person
  again; no old yes is carried over. `pluginGains` in the table lists the calls
  each old permission would gain, and the check holds that list.
- Starting a session in the plugin's own project, or an agent on an issue,
  needs `tabs` as well today. That moves to `sessions:write`, where a person
  would look for it, so `tabs:write` alone no longer allows it.
- `github` goes away. A plugin can ask for it today, and nothing honours it.

### When a call is refused

Nine reasons mean the same for every call: `invalid_request`, `not_allowed`,
`not_signed_in`, `too_large`, `busy`, `unavailable`, `not_supported`,
`revision_moved`, `request_reused`. A call adds its own only when it can say
something more exact, such as `session_not_found`. Today those nine have
83 other spellings. When Nessa can't write down what it is asked to do, the
answer is `audit_unavailable`, because then the caller must look what happened.

A plugin can't follow a session yet: it reads again. Our programs outside Nessa
sign in as the person and may call everything the person may, so what they call
besides these 21 (`connection.getGatewayHealth`, `sessions.follow`,
`voice.getStatus`) is no plugin call.

## The rest, in one minute

There are 445 methods in 13 client groups:

| Group | What is in it |
| --- | --- |
| `sessions` | sessions, turns, reviews, questions, decisions, attachments, changes |
| `projects` | projects, their rules and reply styles |
| `artifacts` | artifacts and folders |
| `issues` | issues, issue providers, GitHub |
| `agents` | the coding agents and their accounts |
| `plugins` | plugins, MCP servers and MCP apps, a plugin's records |
| `machines` | computers, cloud boxes, phones, pairing, other gateways |
| `organization` | people, groups, invites, credentials, agent profiles, connectors |
| `sharing` | shares, share offers, guests, what paired devices may reach |
| `account` | budgets, usage, model keys, the vault |
| `window` | the desktop window, terminals, previews |
| `voice` | voice calls |
| `cloud` | the Nessa Cloud connection, pages, docs, copies, webhooks, the account key |

Signing in and the gateway's own health are in a fourteenth, `connection`. A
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

A permission is `<what>:read`, `:write`, or `:manage` for what only an admin
does. The what is a client group, or something smaller that people decide about
by itself: docs, pages, copies, the account key, records, tabs. The same words name what a credential holds, what a plugin asks for and
what our policy (Cedar) decides. There are 47, and `names.json` lists them.
Four have another word, because the policy already tells them apart:

- `sessions:history` reads stored records, transcripts and attachments.
- `pages:publish` and `pages:share` are apart from `pages:read`.
- `organization:visit` signs what a visitor shows to another gateway.

Holding is said, never guessed: `sessions:write` does not include
`sessions:read`.

No credential can do more after the rename. Each new permission stands for one
decision of today's policy: the same grant, the same conditions, the same
exceptions. One can do less: the list of people in an enterprise goes with the
other reads of the organization, so a credential given only
`conversation.read`, such as an integration's, no longer has it.

Two rules stay beside the permissions, because they decide more than a name can:

- A paired gateway holds `sessions:history` and the other names for what
  `conversation.read` gives today. Inside what it was granted, a rule of its own
  lets it read and use sessions with that. It never gets `sessions:read`.
  `paired` lists the 11 reads and 11 commands.
- Some calls ask the policy a second question, most often whether the owner's
  own window is asking. `secondChecks` lists them by the file that asks. Calls
  that reach an issue provider also ask for `issues:manage`.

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
  `follows.ended`. All `unfollow` calls, `issues.getFollowPage`,
  `grants.getFollowPage` and ten events go.
- **Devices.** `devices` will mean the computers and phones signed in to a
  person's Nessa Cloud account. It takes in `copies.listComputers` and four
  `accountKey` calls. The machines area doesn't use the word.

## What the rename script can't do alone

- **Permissions** need new policy text and new rows in the policy's own tests.
  Splitting `conversation.write` into 18 permissions is a change of code.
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
  Required scenarios: table-as-it-is, row-missing, row-left-over
- **NAMES-002**: No two methods, client calls, events, types, fields of one type, or error codes get the same new name, unless the table lists them as merged.
  Required scenarios: one-name-twice, listed-merge
- **NAMES-003**: A new name is a listed noun and a listed verb. Its area and its client call follow from it. What is called `list` answers `items`. No retired word is left, and a guard, a page and a moment are spelled one way.
  Required scenarios: unknown-words, area-and-client, client-calls, list-answers-items, retired-words, one-spelling
- **NAMES-004**: A method has one permission, about the thing it touches and what it does to it. Each permission stands for one decision of today's policy, so no credential can do more, except where the table says a holder loses it. The policy's other actions, what a paired gateway reaches and every second question to the policy are listed.
  Required scenarios: right-fits, no-wider-holder, policy-actions, reading-policies
- **NAMES-005**: The methods marked for plugins are those the gateway lets plugins call, and every method our own plugins and examples call is marked with who calls it. A plugin permission loses nothing it allows today, and what it gains is listed.
  Required scenarios: plugin-flag, plugin-rights, own-callers, reading-sources
- **NAMES-006**: Nothing that says `session` today for another reason than a piece of work with an agent still says it after the rename.
  Required scenarios: two-sessions

## Verification

All six: `scripts/product-protocol/names.test.mjs`, which holds the table against
the manifest, the schema, the gateway's list for plugins, the Cedar policy and
the sources of our plugins. It runs with `pnpm protocol:check`. Each rule's tests
break the real table and expect it to be found. The check can't judge meaning:
that a code merged into `unavailable` really means that, or that a name fits what
the method does, is for the people who review a row.
