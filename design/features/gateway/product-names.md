# One set of names for the gateway's API

## User intent

Plugins get the client as `window.nessa`, so the names of its calls become a
promise. Saurav asked for one clean rename before there are plugins by others,
for the word most agent tools use for a chat, and for a plugin-facing part that
changes slowly after that (2026-12-23). This page says how things are named. The part
plugins see comes first, because that is the part we promise.

- The whole table: [`protocol/product/names.json`](../../../protocol/product/names.json),
  with every method, event and permission, the client call of each method, and the
  nouns and verbs a name may use.
- Work: [nessa-agent#2634](https://github.com/nessalabs/nessa-agent/issues/2634).

Screens keep the word "chat". The tools Nessa gives to agents are not this API and
keep their own words, such as `threadId`.

## Four choices, made

Everything else on this page follows from `session`, `project` and `turn`, which Saurav
chose first, or from one rule for all calls. These four could go either way. Saurav chose
the first of each on 2026-12-23, so they are final.

| | Final | Not | Why |
| --- | --- | --- | --- |
| 1 | A plugin asks for `sessions.read` | `chats.read` | One word in the code. The person still reads "chats" on the setup sheet |
| 2 | `window` and `machines`, for the screen and the computers | `workspace` and `devices` | `devices` means what is signed in to a Nessa Cloud account |
| 3 | `artifacts.create` saves a new file | `artifacts.save` | `create` makes a new thing everywhere. `save` could also replace one |
| 4 | `records.set` for what a plugin keeps | `plugins.setRecord` | Shorter, and the same word as its right |

## What a plugin can call

A plugin writes `nessa.client.sessions.send(…)`. There are 102 calls, in twelve
groups. A method a plugin may call names one right, and the person says yes to
rights.

| Group | Right | Calls |
| --- | --- | --- |
| `sessions` | `artifacts.change` | `beginAttachmentUpload`, `writeAttachmentUpload` |
| `sessions` | `projects.change` | `setChangeGuide` |
| `sessions` | `projects.read` | `getChangeGuide`, `listChanges`, `readChangeFile` |
| `sessions` | `sessions.change` | `create`, `fork`, `send`, `steer`, `stopTurn` |
| `sessions` | `sessions.read` | `get`, `getEarlier`, `getNote`, `getReceipt`, `list`, `listAll` |
| `issues` | `issues.change` | `create` |
| `issues` | `issues.read` | `get`, `list` |
| `artifacts` | `artifacts.change` | `addComment`, `addReply`, `addVersion`, `create`, `delete`, `resolveComment` |
| `artifacts` | `artifacts.read` | `get`, `list`, `listComments`, `listReplies`, `listVersions`, `read` |
| `records` | `records.change` | `delete`, `set` |
| `records` | `records.read` | `get`, `list` |
| `projects` | `projects.change` | `packFolder`, `readFolderPack`, `setCoordinator`, `setDefaults` |
| `projects` | `projects.change.everywhere` | `create` |
| `projects` | `projects.read` | `getIcon`, `list`, `listRules` |
| `window` | `terminals.change.everywhere` | `closeTerminal`, `openTerminal`, `renameTerminal`, `writeTerminal` |
| `window` | `terminals.read.everywhere` | `getTerminalText`, `listTerminals` |
| `window` | `window.change` | `openTab`, `show` |
| `window` | `window.change.everywhere` | `arrange`, `closePane` |
| `window` | `window.read.everywhere` | `get` |
| `agents` | `agents.change.everywhere` | `applyLaunchSources`, `checkRuntimes`, `setEnabled`, `setExecutablePath`, `setLaunchSource`, `setNativeHooks`, `updateRuntimes` |
| `agents` | `agents.read` | `list`, `listDetails`, `listRuntimes` |
| `machines` | `compute.change.everywhere` | `runComputeGroupScript`, `startComputeGroup`, `startComputeJob`, `stopComputeGroup`, `stopComputeJob` |
| `machines` | `compute.read.everywhere` | `getComputeGroup`, `getComputeJob`, `listComputeAccounts`, `listComputeGroupAddresses`, `listComputeGroups`, `listComputeOffers`, `listComputePrices` |
| `machines` | `machines.change.everywhere` | `deleteBox`, `removeBox`, `removeRemoteGateway`, `renameBox`, `setBoxProvider`, `sleepBox`, `wakeBox` |
| `machines` | `machines.read.everywhere` | `getBoxProvider`, `getOverview`, `listBoxes`, `listRemoteGateways` |
| `connection` | `machines.read.everywhere` | `getGatewayActivity`, `getGatewayHealth`, `getGatewayReach` |
| `account` | `usage.change.everywhere` | `deleteBudget`, `setBudget` |
| `account` | `usage.read.everywhere` | `getUsageSummary`, `listBudgets`, `listUsageModelRequests` |
| `sharing` | `sharing.change` | `revokeShare`, `setShare` |
| `sharing` | `sharing.read` | `listShares` |
| `sharing` | `sharing.read.everywhere` | `getShareCandidates`, `listReceivedShares` |
| `voice` | `voice.change.everywhere` | `startCall` |
| `voice` | `voice.read.everywhere` | `getStatus` |
| `workflows` | `workflows.change.everywhere` | `answerRun`, `delete`, `retryRun`, `save`, `startRun`, `stopRun` |
| `workflows` | `workflows.read.everywhere` | `get`, `getRun`, `getRunStep`, `list`, `listRuns` |

The right says what a call touches, and the group says where a program looks for
it. They differ for the gateway's three calls (`connection`), usage (`account`),
rented machines (`machines`), terminals (`window`), and attachments and changes
(`sessions`).

A call takes one object. An id says what it is the id of, a guard starts with
`if`, and a list answers `items`:

```ts
const { items, next, more } = await nessa.client.issues.list({ projectId, after })
await nessa.client.sessions.send({ sessionId, turnId, requestId, text, attachments: [], files: [] })
await nessa.client.records.set({ key, json, ifRevision: 4 })
```

How a list goes on still differs from call to call. `issues.list` and `records.list`
say with `more` whether there is more now. `sessions.listAll` gives `next` until the
end. `sessions.list` stops at 500 and says `complete: false`. Records also answer a
`place`, to ask later what has changed. One rule for all of them is a proposal below.

### What a plugin asks the person for

A right is a group, `read` or `change`, and how far it reaches. Without
`.everywhere` it is the plugin's own work: its project, its sessions, its
records. To change includes to read, and everywhere includes its own. `agents.read`
shows every agent, because an agent belongs to no project.

The fields a plugin's package has them in, `requestedCapabilities` and
`capabilities`, keep their names, as main decided.

### When a call is refused

Nine reasons mean the same for every call: `invalid_request`, `not_allowed`,
`not_signed_in`, `too_large`, `busy`, `unavailable`, `not_supported`,
`revision_moved`, `request_reused`. A call adds its own only when it can say
something more exact, such as `session_not_found`, or `page_changed`, which
brings the page as it is now. When Nessa can't write down what it is asked to do, the
answer is `audit_unavailable`, because then the caller must look what happened.

A plugin can't follow a session yet: it reads again. Our programs outside Nessa
sign in as the person and may call everything the person may, so what else they
call (`sessions.follow`, `voice.getStatus`) is no plugin call.

## The rest, in one minute

There are 474 methods in 15 client groups:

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
| `workflows` | workflows and their runs |
| `cloud` | the Nessa Cloud connection, pages, docs, copies, webhooks, the account key |

Signing in and the gateway's own health are in a sixteenth, `connection`. A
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
| `watch` | Open a live feed of it. |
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
| A moment | `…AtMs` or `…AtSeconds`, so that the unit is in the name |

A read that goes back in time keeps `before`, next to `after`.

### Session means one thing

`session` is a piece of work with an agent, and nothing else. Being signed in is a
`connection`: `connection.authenticate`, the event `connection.ended`, the address
`/connection`. What an agent program keeps for itself is an agent session, as in
`policyCloseAgentSession`.

### One thing, one name

| Not | But |
| --- | --- |
| conversation, chat, thread | session |
| channel | project |
| execution | turn |
| app (installed) | plugin. An app an MCP server shows is an `mcpApp`, and a page's kind stays `app` |
| subscribe, observe | follow |
| expectedRevision, baseRev, expectedChange | ifRevision |
| cursor | after, and `next` in the answer |
| mimeType | mediaType. MCP's own messages keep `mimeType` |

### Permissions

A credential's permission is spelled the way a plugin's right is, `<what>.read`
or `<what>.change`, and `<what>.manage` for what only an admin does. The what is
the word the plugin's right has for the same call. So `sessions.change` means one
thing in a credential, in a plugin's request and in our policy (Cedar). There are
48, and `names.json` lists them. Four have another word,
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

Each permission stands for one decision of the policy: the same grant, the same
conditions, the same exceptions. Where a permission stands for less than the word it replaced,
or a holder gained by it, the
[access policy](../enterprise/access-policy.md#one-permission-for-each-thing-in-place-of-four)
says so.

Two rules stay beside the permissions, because they decide more than a name can:

- A paired gateway holds `sessions.history` and `artifacts.read`. Inside what it was granted, a rule of its own
  lets it read and use sessions with that. It never gets `sessions.read`.
  `paired` lists the 11 reads and 11 commands.
- Some calls ask the policy a second question, most often whether the owner's
  own window is asking. `secondChecks` lists them by the file that asks. Calls
  that reach an issue provider also ask for `issues.manage`.

## Proposals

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

## Beside the table

- **Devices.** `devices` is kept for the computers and phones signed in to a
  person's Nessa Cloud account. The machines area doesn't use the word.
- **Stored words.** An installed plugin's package, what the person turned off, and
  credentials in use hold the words of their time. A credential with a word the gateway
  does not know still loads and admits nothing
  ([AUTHZ-009](../enterprise/access-policy.md#a-permission-nobody-knows)).
- **Records and audits.** What Nessa writes to its own disk, and the messages of the
  desktop shell to its page, are not this API and keep their own words.
- **Shapes that Rust writes by itself.** A struct that is turned into JSON and read
  back as an API type, such as the ones in `nessa-session-view`, spells the API's names
  with `serde(rename)`. The compiler does not compare the two, the tests do.

## Requirements

- **NAMES-001**: The table has one row for each method and event the contract has, and no row for one it has not.
  Required scenarios: table-as-it-is, row-missing, row-left-over
- **NAMES-002**: No two methods get the same client call.
  Required scenarios: one-name-twice
- **NAMES-003**: A name is a listed noun and a listed verb. Its area and its client call follow from it. What is called `list` answers `items`. No retired word is left, and a guard, a page and a moment are spelled one way.
  Required scenarios: unknown-words, area-and-client, client-calls, list-answers-items, retired-words, one-spelling, earlier-request
- **NAMES-004**: A method has one permission, about the thing it touches and what it does to it. Each permission stands for one decision of the policy, so none lets a credential do more. The policy's other actions, what a paired gateway reaches and every second question to the policy are listed. A place outside the manifest that names the administration permission of a method again is listed by hand (`namedAgain`, a file or one statement of a policy), and the check holds each listed place to the permission that method asks for. It does not find a place nobody listed.
  Required scenarios: right-fits, no-wider-holder, policy-actions, reading-policies
- **NAMES-005**: A plugin's right for a method is the one the manifest declares. A right and the method's permission name one group. Every method our own plugins and examples call is marked with who calls it, and a plugin page calls only what plugins may.
  Required scenarios: plugin-rights, own-callers, reading-sources

## Verification

All five: `scripts/product-protocol/names.test.mjs`, which holds the table against
the manifest, the schema, the Cedar policy and
the sources of our plugins. It runs with `pnpm protocol:check`. Each rule's tests
break the real table and expect it to be found. The check can't judge meaning:
that a code merged into `unavailable` really means that, or that a name fits what
the method does, is for the people who review a row.
