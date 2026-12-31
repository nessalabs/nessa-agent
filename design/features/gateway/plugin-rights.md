# What a plugin may do, by group

## User intent

A plugin asks for access the way an API token names its scopes, and the person
says yes or no (Saurav, 2026-12-23: "it's almost like how api access works right
with tokens that get minted"; "we shouldn't limit what plugins can do they'll ask
for access and users provide that either way"). Opening more of Nessa to plugins
is one line where the call is declared, not a new permission built by hand.

Sources:

- [Plugins use Nessa's client, with permissions by server group (#2582)](https://github.com/nessalabs/nessa-agent/issues/2582)
- [Plugins](plugins.md), PLUGIN-002, PLUGIN-004, PLUGIN-009 and PLUGIN-019
- [Full chat access](plugin-chat-access.md)

## The one primitive

A **right** is a group, an access and a reach: `sessions.read`, `sessions.change`,
`sessions.change.everywhere`. One right names no part: `everything` is all of them.

| Part | Values | Means |
| --- | --- | --- |
| Group | `chats`, `issues`, `artifacts`, `records`, `workspace`, `devices`, `terminals`, `sharing`, `compute`, `voice`, `usage`, `agents`, `projects`, `workflows`, `simulators`, `messages` | Which part of Nessa. `workspace` is Nessa's window: what is opened in it, what is on screen, and how it is arranged. `devices` is the computers and cloud boxes Nessa runs on. `terminals` is the shells open on this computer. `sharing` is who else may see or use the person's work. `compute` is machines rented with the person's money. `voice` is spoken calls about a chat. `usage` is tokens, spend and cost limits. `agents` is which agents and models there are, and how each one runs. `projects` is a project's folder, notes, rules and settings, and what changed in its files. `workflows` is the person's workflows and their runs. `simulators` is the iOS simulators of this Mac: which there are, what is on their screens, and using them. `messages` is the person's own text messages on this Mac, and who they are with. |
| Access | `read`, `change` | To change includes to read. |
| Reach | none, or `everywhere` | None is the plugin's own: its project, its chats, its records. `everywhere` is everything of the person's, and includes its own. |

## Decisions

- Each Product method that a plugin may call names its right once, as `right` in
  `protocol/product/manifest.json`. The groups are declared beside it as
  `rightGroups`, each listing how far its reading and its changing reach. The Rust and
  TypeScript lists of rights, and which right a method needs, are generated from
  there. Rejected: the hand-kept list of methods and one permission each, which
  had to agree in seven places.
- A method with no `right` is no plugin's to call. That is how keys, sign-in, a
  plugin's own permissions, and answering a review or a question for the person
  stay out: nothing lists them as refused, they are never offered.
- The rights sit on the app's own credential, as its permissions did. What the
  person turned off is still the store's (`turned_off`), and a credential holds
  the package's requests less that.
- One Cedar permit, `app_call.right`, compares what the method needs and whose
  work the call names with the rights held. One forbid, `app_call.shape`, holds
  what a request may never carry, or only with more: full access needs
  `sessions.change.everywhere`, an issue lead needs `sessions.change` and the
  plugin's own project, and naming a chat for an issue needs a right to change
  chats. Whose chat it is stays the conversation policy's.
- A plugin looks after what it made, issues and chats alike, and is told which right a
  refused call lacks: [managed work](managed-work.md).
- Creating, sending and stopping are one right, `sessions.change`. A plugin that
  asked for one of them before the upgrade can do all three after it, start its
  chats in its own project, put an issue's agent lead there, and read what it
  works in: its own chats, and those the person started in its project
  (PLUGIN-016). It reaches no other chat. The agent in a chat of the
  plugin's project uses a thread tool on the same terms: starting, messaging, stopping and closing need
  `sessions.change`, following needs `sessions.read` or more.
- A right is on only while every right it includes is on. Turning `sessions.read`
  off turns `sessions.change` and both `everywhere` rights off with it, and turning
  `sessions.change` on turns `sessions.read` on. Rejected: a switch that says off for
  reading while changing still reads. Which right includes which is generated
  (`PluginRight::included`, `appRightsIncluded`). The policy table holds the Cedar
  permit to it, and `setup-sheet.test.ts` the window's table, since a model does
  not import the client.
- Artifacts have rights of their own (Saurav, 2026-12-23: "Artifacts also why
  not"). A right to chats gives nothing of their artifacts, and the other way
  round, so the setup sheet can say each in one line. The library, opened by a
  plugin, is only the artifacts it could read one by one.
- What a plugin writes is recorded as the person's with the plugin beside it, as
  a saved artifact already was: a version by its source, a comment by its
  author's surface (`app:<id>`), so no store changed shape. The same action id
  from two plugins, or from the person, is two actions. A plugin's comments count
  against a limit of its own, never the person's.
- `artifacts.change` includes deleting. A plugin that held it only to save can
  now edit, comment on and delete what is in its own project, and nothing else.
- Saving into another project starts a chat there, so it needs both rights that
  change everywhere, artifacts and chats. Nothing is saved without a chat.
- `artifacts.read` gives the bytes of a file the chat holds to whoever names it by
  digest. A plugin that also reads chats learns the digest of a file the person
  attached, so the two rights together read it, as the person would expect of
  one that reads the chat and its files. With one of them alone it cannot.
- Upload tickets are counted per chat (16) and organization (32), not per plugin.
  One that begins uploads in two chats and sends nothing holds up attaching in
  every chat until they lapse, up to 5 minutes, and again if it goes on. Turning
  its right off stops new ones; those already given still take that long.
- `artifacts.markOpened` stays the person's: it says what they looked at.
- Whose chat an upload is kept in is one question, `attachment.keep`, asked of
  the conversation policy for a person and a plugin alike. A plugin's page has no
  network, so its upload goes over its own session in pieces (`attachments.writeUpload`),
  the way a phone's does.
- Every right that reaches everywhere is a critical card of its own and is off
  until the person turns it on. A right to the plugin's own work is an ordinary
  line.
- A group with nothing that is the plugin's own reaches only everywhere, so it is
  a critical card and starts off. A method says so in its right,
  `usage.read.everywhere`, and the gateway asks policy for no less. A group may
  hold both kinds: opening the plugin's own chat, or a tab beside its page
  ([Tabs a plugin opens](../desktop/app-tabs.md)), is `window.change`, folding
  the person's sidebar is `window.change.everywhere`.
  Rejected: an own reach that is refused on every call, which would be a switch
  that does nothing.
- `usage` is such a group. The ledger counts by organization, team and person,
  not by plugin or project. Rejected for now: the spend of the plugin's own chats
  as an own reach, until a plugin needs it, since the ledger does not say whose
  plugin a chat is.
- What is on screen is one person's, so seeing and arranging it is everywhere only.
  `window.get` answers which chat a pane shows by id and nothing about it:
  its title and messages are the chats group's. Opening, focusing or closing a
  chat's pane needs that chat to be one the plugin may read, and the window to
  list it: one in a project the person sees, with a message in it. The change
  takes the path an agent's does, and its record names the plugin and the person it acts for.
- `devices` is the computers Nessa runs on and reaches: this one, those added over
  SSH, and cloud boxes. What hands over or takes a credential stays closed:
  making a cloud box or asking for one again, adding a computer, reading its
  credential, pairing a phone and setting up a cloud account. Draining the server
  stays closed too, since a plugin that left it drained would stop all work.
- `terminals` is a person's terminals, everywhere only: a shell runs as the person and
  can go to any folder, so one that starts in the plugin's own project is no smaller
  a thing to allow. The plugin works in the person's own list, where the person sees
  each terminal it opens and what it types. A terminal's screen is not pushed to a plugin, so
  `terminals.getText` answers a terminal's lines as text, and showing one in a view
  (`terminals.attach` and what goes with it) has no right. Reading is through a view
  that never takes the size, so a terminal the person looks at does not change.
  Which programs come back after a restart has none either: it decides what runs
  when nobody is there. Each call that changes a terminal is written down before it
  is made, by method and terminal, and never what was typed. Rejected: refusing a
  plugin a terminal the person opened, which a shell of its own gets around.
- `compute` is the person's rented machines, everywhere only: the accounts, the money
  and the machines are the person's, and a provider keeps no record of which plugin
  asked. Connecting an account takes a key and letting one go can leave machines
  running, so neither has a right. The rights also open the machine tools to agents in
  the plugin's own chats, so a plugin's work can go on where it rented. Rejected: an
  own reach, which would need a record of Nessa's beside the provider's.
- `sharing` is the shares of chats and projects with people and teams. Its own reach
  is the plugin's project and the chats made for it. It decides who reaches work,
  not what the plugin reaches: sharing a chat does not let the plugin read it, and
  a plugin is nobody to share with. A list of shares names each piece of work by
  its title, so that a person can be shown what is shared. Left closed for now:
  sharing with someone outside the organization, though a plugin can take such a
  share away; sharing an issue, whose
  policy does not know a plugin's rights; reading the chats of a project others
  shared (`shares.listSessions`), which is reading chats; shares with a paired device,
  which name its credential; and offers to other gateways.
- `voice` is calls on the person's one saved key, so it is everywhere only: whichever
  chat a call is about, it spends the same key. The call itself is about one chat,
  which has to be one the plugin may use, so it needs the chats right for that chat
  too, and a right to change chats at all: Cedar's `app_call.shape` asks for the
  second. The server answers a pass that starts calls for one minute; what the plugin
  says on them, and for how long, is between it and the provider, and the server
  does not count or limit them. Saving or forgetting the key has no right, and neither has the
  Decisions call and what goes with it, since that answers for the person.
- `workflows` is everywhere only. A run asks agents on the person's plan and goes on
  after the plugin is gone, so what a plugin starts is the person's from the start.
  Changing includes answering a run's question for the person, which is a step of a
  workflow they made, not a review of an agent's action
  ([rules](workflows.md)).
- Setting a cost limit is `usage.change`, not organization policy: it is part of
  the same page in Settings, and the person who may allow it is an admin. The
  limit is kept as set by the plugin's own principal.
  Keeping what a limit was before, for a person's change or a plugin's, is
  [#2606](https://github.com/nessalabs/nessa-agent/issues/2606).
- An agent belongs to Nessa, not to a project. Seeing the agents there are is an
  ordinary right, `agents.read`. Changing one changes it for every chat, so
  `agents.change.everywhere` is the only right to change: a critical card, off at
  first. It turns agents on and off, picks the program each one starts from, lets
  one run its own hooks, looks for the programs again, and restarts the gateway so
  a pick takes effect. The card says that the program may be any on this computer,
  and that an agent's own hooks can approve actions without asking.
  An agent's accounts and keys (`agentAccounts.*`, `modelKeys.*`) have no right.
- Following a thing needs the right that reading it needs ([FOLLOW-041](following.md)).
- `agents.read` answers what the person's window sees: the paths of the agents'
  programs, and the names of credential variables set in the shell, never a
  value. Reading the status can start the sign-in checks it starts for the
  window.
- A plugin's own project is the one its setup made (PLUGIN-009), for as long as
  it is the person's: once they move it to a team, the plugin reaches it no more.
  With `projects.read` it lists that project alone, and reads its icon, its rules
  and what changed in its files; a chat it started outside that project is not in
  it. With `projects.change` it also changes that project's settings, copies its
  folder, and keeps the guide to a change. `projects.read.everywhere` and
  `projects.change.everywhere` are the same for every project of the person's
  and for work in no project. Projects a team owns are not reached.
- Making a project is `projects.change.everywhere`: a new project is the
  person's, never the plugin's, and its folder may be any on this computer, which
  it can then copy. Its instructions reach agents as the person's own. The card says all
  three. A plugin cannot connect a tracker while making one, since that uses the
  person's connected accounts, and making one at full access also needs
  `sessions.change.everywhere`, as a chat does.
- What a plugin makes or copies is kept in the settings audit under its own name,
  before and after, since the project itself names only the person. Its request
  ids are its own, so one never answers for the person's or another plugin's.
- Moving a project to another owner, choosing the machine it runs on
  (`projects.setHome`), filling a copy made on another machine
  (`projects.writeFolderPack`), and confirming a rule for the person have no right. A
  plugin names no environment anywhere else either.
- There is no limit on how many projects one plugin makes, only the person's own
  of 1000.
- Whose project it is, and the right it takes, are both asked of the conversation
  policy (`ownership.cedar`) too, so a call that got past the first check with
  the smaller reach is still refused there.
- `everything` includes every right there is, at every reach, and those of groups
  opened later. The generator adds it, no group may take its name, and no method
  asks for it. Policy is never told of it: the rights it includes are given to
  Cedar in its place (`PluginRight::included`), so no policy has a second way to say
  yes. Rejected: a list of every right in the package, which each new group makes
  too short.
- It opens nothing that has no right. Passwords, keys, sign-in, a plugin's own
  permissions, other plugins, organization policy and answering for the person
  stay closed to it as to every plugin. The card names the first five, and says
  that the plugin can have any program on this computer run and agents act without
  asking.
- A person allows it only when the plugin asks for it. A plugin may ask for it
  beside narrower rights, so that it still works while `everything` is off.
- The permission to use the person's GitHub sign-in is gone. No method ever
  read it.
- Installed plugins keep what they have. The store rewrites each manifest and
  what is off from the old names to the rights, once, when it is first opened.
  A right that covers several old permissions is off if any of them was off, so
  an upgrade never turns on what the person turned off. An old permission that
  was off but already given by a wider one that was on (`read` under
  `allChats`) took nothing away, so it does not turn the wider right off now.
  `tabs` was also what let a plugin start chats in its project, so `tabs` off
  turns `sessions.change` off, unless `allChats` was on.
- What only two old permissions gave together is asked for again, not assumed.
  `allIssues` without `issues` reached nothing and is dropped. `issues` with
  `tabs` could start an agent on an issue, which now needs `sessions.change`: the
  upgrade does not add it, so the plugin's next version that asks for it opens
  the setup sheet. A plugin with a server that asked only for `github` must
  still ask for something: it asks for `records.read`, off. Each rewrite is in
  the apps audit, with what was asked for and off before and after.
- A manifest that changed has a new digest, so a team's approval of the old
  bytes no longer covers it.
- A package still names what it asks for in `requestedCapabilities`, and an
  issued credential's rights are still answered as `capabilities`. Only the
  names inside them changed; renaming the fields is a change to every package
  for no new meaning.
- A credential stored under the old names admits nothing. The window signs a
  plugin in again by itself. A plugin that runs its own program needs its access
  given again, as after any permission change.

## One call, in order

An app signs in on the same session route as any client, with the credential the
owner issued it. `crates/nessa-gateway/src/product/app_session.rs` then takes
each request through these steps:

| Step | When it fails |
| --- | --- |
| The method names a right in the manifest | `not_allowed` |
| Its parameters decode, which says whose work it names and what else it asks for | `invalid_request` |
| The credential is still current | the session closes |
| Cedar `appCredential.call` admits that right at that reach, with what else is asked | `not_allowed` |
| The conversation handler runs it as the app's own principal, and `appCredential.use` holds how much the app may keep and run | `plugin_limit_reached`, or the handler's own answer |

The app's identity holds none of the grants the ordinary Product dispatcher
authorizes by, so it is never handed to that one.

## Requirements

- **APPRIGHT-001**: A method is open to plugins only when the manifest gives it a right in a declared group. An unknown group, access or reach fails the generator, and a method without a right is refused to every plugin. Two calls about the connection itself need none: stopping a follow of its own, and `connection.get`, which tells the plugin again what it was told when it signed in. The client asks it on a quiet connection to see that the gateway is still there, so it is answered at once, also while another call runs, and is not in the session journal.
  Required scenarios: right-declared-once, unknown-right-refused, no-right-refused
- **APPRIGHT-002**: A plugin calls a method exactly when it holds the method's group at the same or greater access and reach. `change` includes `read`, and `everywhere` includes its own. No other right helps. A plugin is a member of no team, the whole organization's included: what a team owns is not the plugin's.
  Required scenarios: plugin-in-no-team, read-changes-nothing, change-reads, everywhere-includes-own, own-is-not-everywhere, other-group-refused
- **APPRIGHT-003**: A plugin forks, stops, sends and steers in its own chats with `sessions.change`, and in no other chat of the person's.
  Required scenarios: own-chat-forked, persons-chat-refused
- **APPRIGHT-004**: The setup sheet, and the plugin's page in Settings, name each right in plain words. One that reaches everywhere is its own critical card and starts off, on setup and when an update asks for it the first time. The gateway holds the same when an install or an approved update names no choice at all: what reaches everywhere stays off, and what was already off or on stays as it was. A list that is sent is the whole choice, an empty one included. A switch that is off gives nothing: turning a right off turns off every right that includes it, and turning one on turns on every right it includes, of those the plugin asks for. A group whose rights disagree is drawn as one row each, so no switch reads off while part of what it stands for is on. The audit of a change names the others that moved.
  Required scenarios: critical-cards, everywhere-critical, off-until-allowed, switches-agree, unnamed-stays-off
- **APPRIGHT-005**: A credential kept under names that are no rights now admits no call, and says so as a refusal rather than failing to load.
  Required scenarios: old-credential-admits-nothing
- **APPRIGHT-006**: A store of the version before keeps each plugin, what it asks for and what is off, in the new names, gives nothing the person had turned off, records each rewrite in the apps audit once, and lets the next version ask for what the old names did not cover.
  Required scenarios: store-upgraded, off-stays-off, rewrite-audited, update-asks-for-the-rest
- **APPRIGHT-007**: A right in a group with nothing of the plugin's own exists only everywhere, and its methods are asked for at that reach. A plugin with `usage.read.everywhere` reads tokens, spend and cost limits and changes none; one with `usage.change.everywhere` also sets and removes limits, and a limit it set names it as the one who set it. A plugin without either is refused both. An answer too big for one message is refused `too_large`, and the plugin's session goes on. A plugin's credential takes its owner's standing in the organization, as the owner's own window does: while the owner is suspended, removed or not listed, every call is refused, whatever its rights.
  Required scenarios: no-own-part, usage-read-changes-nothing, limit-set-by-plugin, owner-not-active
- **APPRIGHT-008**: With `artifacts.read` a plugin lists, reads and follows the versions and comments of the artifacts in chats made for it; with `artifacts.read.everywhere`, of those in every live chat its person owns. It finds no other artifact, in the library or by name: not another person's, not a group's, not the decision helper's. The right is read from the credential as it stands at the call.
  Required scenarios: own-artifacts-read, persons-artifacts-read, library-lists-what-it-reads, chat-rights-read-no-artifact, page-works-with-artifacts
- **APPRIGHT-009**: With `artifacts.change`, at the same two reaches, a plugin uploads and records a new version, deletes an artifact, and comments, replies and resolves. A deletion takes the artifact out of every chat, and reaches one only through the chat it was made in: not one that was linked into a chat the plugin reaches, nor one that has no such chat. A version, a deletion and a comment are recorded as the person's with the plugin named, and a version and a comment are shown so. Resolving keeps no author, a person's or a plugin's. A right turned off while a change waits its turn stops that change. A retry is answered once, two plugins never meet in one retry, and a plugin's comments never use up its person's.
  Required scenarios: own-artifacts-changed, persons-artifacts-changed, named-with-its-person, retry-is-per-plugin, separate-comment-limit, turned-off-while-waiting, page-works-with-artifacts
- **APPRIGHT-010**: A plugin saves a new artifact in its own project with `artifacts.change`, and in another of the person's projects only with `artifacts.change.everywhere` and `sessions.change.everywhere` together.
  Required scenarios: save-elsewhere-needs-both
- **APPRIGHT-011**: A plugin with `agents.read` sees the agents, their models and whether each can run, and changes none of them. With `agents.change.everywhere` it changes them for all of Nessa, and the record of each stored change names the plugin, not the person. A change policy or the agent's own rules refuse is journaled with the agent it named, a program that was tried and found invalid among them. Looking for the programs again stores nothing and has no record. No right opens an agent's accounts or keys.
  Required scenarios: read-changes-nothing, change-named-in-audit, change-is-critical, accounts-stay-closed
- **APPRIGHT-012**: A plugin with `projects.read` lists and reads its own project and no other, and changes none. With `projects.change` it changes its own. With `everywhere` it does the same for each project of the person's, and never for a team's or another person's. A project it makes belongs to the person. A change that is refused is journaled with the project it named, and one that is made is in the settings audit as the plugin's. Its reach ends with its credential.
  Required scenarios: own-is-not-everywhere, read-changes-nothing, made-for-the-person, team-stays-closed, refusal-journaled, recorded-as-the-plugin, reach-ends-with-the-credential
- **APPRIGHT-013**: `everything` admits a plugin to each method that has a right, at every reach, and to no other. It is one critical card, off at first, that names what stays closed. Turning any other right off turns it off, and turning it on turns on all the plugin asks for.
  Required scenarios: every-group-and-no-more, one-card-off-at-first
- **APPRIGHT-014**: A plugin with `window.read.everywhere` reads what each of its person's open windows shows, and changes nothing there. One with `window.change.everywhere` also arranges a window and closes a pane, recorded in the window-control audit as the plugin acting for the person. Any other right gives neither, and no plugin reaches another person's window. When the windows do not fit one message, the newest that fit are listed and the answer says it is not complete.
  Required scenarios: window-read-back, only-its-persons-window, plugin-arranges-window, list-cut-short
- **APPRIGHT-015**: A plugin with `machines.read.everywhere` reads this computer, the person's other computers and cloud boxes, and how much is running, and changes none of them. One with `machines.change.everywhere` also wakes, stops, renames and deletes a cloud box, chooses the cloud, and forgets a computer, each recorded under the plugin's own principal, and a refused one is journaled with the computer or box it named. No method that takes or answers a credential has a right.
  Required scenarios: devices-read-changes-nothing, computer-forgotten-by-plugin, no-credential-method-open
- **APPRIGHT-016**: With `sharing.read` a plugin sees who its own project and the chats made for it are shared with, and with `sharing.change` it also shares them, changes a share and takes it away. The everywhere reaches do the same for every chat and project its person owns, and read what others share with that person and whom they could share with. No right reaches another person's or a team's work, shares work with its own owner, with a plugin or outside the organization, or shares an issue. The decision helper's chats are not there for it. Each share names the plugin as who made it, and a refused one is journaled with the work it named. A deleted chat takes no new share.
  Required scenarios: every-right-on-every-owner, plugin-shares-persons-chat
- **APPRIGHT-017**: A plugin with `terminals.read.everywhere` lists its person's terminals and reads the lines of each as text, the newest or from a line on, and the terminal keeps its size. One with `terminals.change.everywhere` also opens a shell in a project of its person's or runs a command where one of that person's chats works, types into a terminal, renames it and closes it. No right reaches another person's terminals, chats or projects, a deleted chat, or a chat of the decision helper's. Each such change is journaled under the plugin's principal and its person before it is made, without what was typed, and one that cannot be journaled is not made. One that is then refused is journaled as refused; one the terminal did not confirm is left to the terminal's own record, which names the plugin. A terminal it opened is journaled again by its id, and if only that second entry cannot be kept, the terminal stays open. A permission taken away while a change is being journaled holds from the next call, except for opening one. More lines than fit one message are cut to those that do.
  Required scenarios: plugin-runs-command, read-types-nothing, only-its-persons-place, read-cut-short, long-output-read, unrecorded-change-not-made, record-names-plugin
- **APPRIGHT-018**: A plugin with `voice.read.everywhere` reads whether a voice key is saved, never the key. One with `voice.change.everywhere` also starts a call about a chat that its chats right lets it change, and about no other: not one missing, deleted, or anyone else's. It starts no call over the Decisions queue. The call is recorded under the plugin's principal before the key is used, and a refused one is journaled with the chat it named.
  Required scenarios: plugin-starts-call, call-needs-the-chat, no-decisions-call
- **APPRIGHT-019**: A plugin with `compute.read.everywhere` sees which accounts are connected, what they offer, the price list, and what runs, and rents nothing. One with `compute.change.everywhere` also rents a group with a time limit, works on it and gives it back, each recorded with the plugin's principal, and a refused change is journaled with the provider and group it named. No right connects or lets go an account. An agent in a chat made for the plugin may read a machine with the reading right and use one with the changing right; a chat of no plugin, or of one whose right was turned off, may do neither.
  Required scenarios: plugin-rents-and-its-agent-works-there, refused-change-names-machines, no-key-method-open, only-that-plugins-chats
- **APPRIGHT-020**: A plugin with `workflows.read.everywhere` sees its person's workflows and runs and changes none. One with `workflows.change.everywhere` also saves, deletes, starts, answers, stops and tries again, each recorded with the plugin's principal. No other right gives either, and no plugin reaches another person's.
  Required scenarios: plugin-runs-a-workflow, read-changes-nothing, change-is-critical
- **APPRIGHT-021**: A plugin with `simulators.read.everywhere` sees which iOS simulators this Mac has and what is on the screen of one, also as a live picture, and changes none. One with `simulators.change.everywhere` also starts, stops and uses them; turning one on or off is recorded with the plugin's principal, and a refused change is journaled with the simulator it named.
  Required scenarios: read-changes-nothing, refused-change-names-simulator, plugin-uses-a-simulator
- **APPRIGHT-022**: A plugin with `messages.read.everywhere` finds people, lists talks and reads the person's text messages on this computer. No other right gives any of it, except `everything` (APPRIGHT-013).
  Required scenarios: plugin-reads-messages

## Verification

- APPRIGHT-001: `scripts/product-protocol/protocol-generation.test.mjs`
  (right-declared-once, unknown-right-refused), and `spec_appright_001_*` in
  `crates/nessa-gateway/tests/product/app_session.rs` (no-right-refused).
- APPRIGHT-002: `spec_appright_002_*` in
  `crates/nessa-auth-adapters/src/cedar/policy_table_tests.rs`, every open
  method against every right at both reaches, with `app_call.right` in the
  mutant check; eval story `verification/eval/desktop/stories/app-right-exact.ts`
  over a running gateway; and `spec_appright_007_*` in
  `crates/nessa-auth-adapters/src/local/registry/app_credentials.rs`
  (plugin-in-no-team).
- APPRIGHT-003: `spec_appright_003_*` in
  `crates/nessa-conversation/tests/conversation/app_chats.rs`.
- APPRIGHT-004: `setup-sheet.test.ts`, `plugins-tab.test.tsx`,
  `spec_appright_004_*` in `crates/nessa-gateway-work/tests/installed_apps_use_cases.rs` (an
  install and an update that name no choice), and in
  `crates/nessa-gateway/tests/product/socket/installed_apps/credentials.rs`
  (the gateway's answer and its audit, whatever the window sends), and eval story
  `verification/eval/desktop/stories/plugin-chat-access.ts`, and
  `verification/eval/desktop/stories/app-install-names-no-choice.ts` over a running
  gateway (unnamed-stays-off).
- APPRIGHT-005: `spec_appright_005_*` in
  `crates/nessa-auth-adapters/src/local/registry/app_credentials.rs`.
- APPRIGHT-006: `spec_appright_006_*` in
  `crates/nessa-app-package/tests/installed_store.rs`, from a stored version 8
  database, and in `crates/nessa-gateway-work/tests/installed_apps_use_cases.rs`
  (rewrite-audited, update-asks-for-the-rest).
- APPRIGHT-007: `scripts/product-protocol/protocol-generation.test.mjs`
  (no-own-part), `spec_appright_007_*` in
  `crates/nessa-gateway/tests/product/app_session.rs` and
  `crates/nessa-gateway/tests/product/socket/installed_apps/admission/core.rs`, and eval story
  `verification/eval/desktop/stories/app-right-usage.ts` over a running gateway
  (usage-read-changes-nothing, limit-set-by-plugin). `spec_appright_007_*` in
  `crates/nessa-auth-adapters/src/local/registry/app_credentials.rs`
  (owner-not-active).
- APPRIGHT-008, 009: `spec_appright_008_*` and `spec_appright_009_*` in
  `crates/nessa-conversation/tests/conversation/app_artifacts.rs`, and `an_apps_window_is_its_own` in
  `artifact_comments_store.rs`; `artifacts-gateway.test.ts` (named-with-its-person
  in the window); and eval story `verification/eval/desktop/stories/app-artifacts.ts`,
  a plugin's page that reads, rewrites and comments on the person's artifact, and
  is refused once the person turns its right off.
- APPRIGHT-010: `spec_appright_010_*` in the policy table, and
  `spec_plugin_003_a_save_asks_for_the_project_it_names` in
  `crates/nessa-gateway/tests/product/app_session.rs`.
- APPRIGHT-011: `spec_appright_011_*` in
  `crates/nessa-gateway/tests/product/socket/installed_apps/admission/rights.rs`
  (read-changes-nothing, change-named-in-audit) and in
  `crates/nessa-gateway/tests/product/app_session.rs`; accounts-stay-closed in
  `spec_appright_001_*` there; `setup-sheet.test.ts` (change-is-critical); and
  eval story `verification/eval/desktop/stories/app-agents.ts` over a running
  gateway.
- APPRIGHT-012: `spec_appright_012_*` in
  `crates/nessa-conversation/tests/conversation/app_projects.rs` (every project
  action against every right, whose project it is, and the service),
  `crates/nessa-gateway/tests/product/app_session.rs` and
  `crates/nessa-gateway/tests/product/socket/installed_apps/admission/rights.rs`
  (made-for-the-person, refusal-journaled); `setup-sheet.test.ts` (the cards);
  and eval story `verification/eval/desktop/stories/app-projects.ts` over a
  running gateway.
- APPRIGHT-013: every row of `spec_appright_002_*` in
  `crates/nessa-auth-adapters/src/cedar/policy_table_tests.rs`, which takes
  `everything` as a right like the others; `spec_appright_013_*` in
  `crates/nessa-conversation/tests/conversation/app_projects.rs` and
  `crates/nessa-gateway/tests/product/socket/installed_apps/admission/rights.rs`;
  `protocol-generation.test.mjs` (no group takes the name); `setup-sheet.test.ts`
  (one-card-off-at-first); and eval story
  `verification/eval/desktop/stories/app-everything.ts` over a running gateway.
- APPRIGHT-014: `spec_appright_014_*` in
  `crates/nessa-conversation/tests/conversation/app_chats.rs` (every right, and
  another person's window: only-its-persons-window) and
  `crates/nessa-gateway-desk/tests/window_methods.rs` (window-read-back,
  list-cut-short), and eval
  story `verification/eval/desktop/stories/app-right-window.ts`
  (plugin-arranges-window).
- APPRIGHT-015: `spec_appright_015_*` in
  `crates/nessa-gateway/tests/product/app_session.rs` (no-credential-method-open)
  and `crates/nessa-gateway/tests/product/socket/installed_apps/admission/core.rs`
  (devices-read-changes-nothing, computer-forgotten-by-plugin), and eval story
  `verification/eval/desktop/stories/app-right-devices.ts` over a running gateway
  (devices-read-changes-nothing).
- APPRIGHT-016: `spec_appright_016_*` in
  `crates/nessa-conversation/tests/conversation/app_chats.rs`
  (every-right-on-every-owner), and eval story
  `verification/eval/desktop/stories/app-right-sharing.ts`
  (plugin-shares-persons-chat).
- APPRIGHT-017: `spec_appright_017_*` in
  `crates/nessa-gateway/src/terminal/tests.rs` (read-cut-short, record-names-plugin),
  `crates/nessa-gateway/src/terminal/engine.rs` over the real screen (long-output-read),
  `crates/nessa-conversation/tests/conversation/app_chats.rs`
  (only-its-persons-place) and `crates/nessa-gateway/tests/product/socket/installed_apps/admission/core.rs`
  (unrecorded-change-not-made), and eval story
  `verification/eval/desktop/stories/app-right-terminals.ts` over a running gateway
  (plugin-runs-command, read-types-nothing).
- APPRIGHT-018: `spec_appright_018_*` in
  `crates/nessa-gateway/tests/product/socket/installed_apps/admission/rights.rs`
  (call-needs-the-chat, no-decisions-call), `app-call-changes-chats` and `app-call-is-its-chats` in the
  `nessa-auth` policy table, and eval story
  `verification/eval/desktop/stories/app-right-voice.ts` over a running gateway
  (plugin-starts-call).
- APPRIGHT-019: `spec_appright_019_*` in
  `crates/nessa-gateway/tests/product/app_session.rs`
  (refused-change-names-machines) and
  `crates/nessa-conversation/tests/conversation/access_policy.rs`
  (only-that-plugins-chats), `crates/nessa-gateway/tests/product/socket/compute.rs`
  (no-key-method-open), and eval story
  `verification/eval/desktop/stories/app-right-machines.ts` over a running gateway
  (plugin-rents-and-its-agent-works-there).
- APPRIGHT-020: every row of `spec_appright_002_*` in
  `crates/nessa-auth-adapters/src/cedar/policy_table_tests.rs`;
  `crates/nessa-gateway-work/tests/workflows.rs` (read-changes-nothing);
  `setup-sheet.test.ts` (change-is-critical); and eval story
  `verification/eval/desktop/stories/workflow-runs.ts` over a running gateway
  (plugin-runs-a-workflow).
- APPRIGHT-021: every row of `spec_appright_002_*` in
  `crates/nessa-auth/src/adapters/cedar/policy_table_tests.rs`
  (read-changes-nothing); `spec_appright_021_*` in
  `crates/nessa-gateway/tests/product/app_session.rs`
  (refused-change-names-simulator); and eval story
  `verification/eval/desktop/stories/plugin-simulator.ts` over a running gateway
  (plugin-uses-a-simulator).
- APPRIGHT-022: every row of `spec_appright_002_*` in
  `crates/nessa-auth-adapters/src/cedar/policy_table_tests.rs`, and eval story
  `verification/eval/desktop/stories/plugin-reads-messages.ts` over a running
  gateway and made-up messages.
