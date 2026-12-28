# Install an app once and let it work like a project

## User intent

A person sets up an app once. One sheet shows everything the app may do,
where it will show in the sidebar, and who vouches for it. After setup the
app just works: it has its own project with tabs beside it, opens issues an
agent picks up, saves artifacts that are listed under its name, and never
asks again. Powerful permissions (running programs on this computer,
reading or using all the person's chats) are possible, but they stand
out on the sheet as red cards with the app's reason. Apps Nessa ships are
marked as made by Nessa; anything else says it is a local app and that the
choice is the person's. A team's admins can approve app versions and block
apps by where they come from.

Sources:

- [Everything is a plugin (#2414)](https://github.com/nessalabs/nessa-agent/issues/2414)
- [Plan: one way to extend Nessa](https://claude.ai/artifact/Ti1uTPUTGZLT1ZRXW8Pv49),
  section "Setup asks once; trust and placement"
- [Setup sheet mock](https://claude.ai/artifact/Cddmaz7d4ouKkohzRK3xck)
- Saurav, 2026-12-20: "we can just ask them once at the first [...] I don't
  want it asking like too many permission just to open an issue or like work
  on an issue"; "these apps should be able to ask for those permissions on
  that initial setup screen [...] for critical permissions like that, we
  should surface those nicely with some like red text"; "this is a local app
  that you're running, and it's up to you to decide. For core apps that we
  ship [...] this is made by us"; "teams to also certify things on their own
  from admin side, or block using any kind of apps from certain domains";
  "every app should be registered in some way locally"; "it should request
  us that slot and we can give it that slot".
- [Catalogue sections (#2443)](https://github.com/nessalabs/nessa-agent/issues/2443)
  and the Plugins mock's `plugins()` screen: Settings › Plugins shows
  Installed, then "Made by Nessa", then "From your team"; a card not yet
  installed shows a + and its page has Add.

A person browses what they could add in Settings › Plugins: the apps Nessa
ships and the versions their team approved, each once, apart from what is
already installed. Add opens the same setup sheet as any install, with its
trust tag, and the app then shows under Installed.

## Observations and assumptions

- The installed app's row stays in `InstalledAppStore`
  (`crates/nessa-app-package/src/infrastructure/installed_store.rs`), which
  ADR 1705 P2-3 later ports as `AppsStore` (outcome S18e). This feature adds
  columns to that one store (setup step, generation, source and trust, the
  derived project id) and creates no other store.
- One owner per permission kind. Gateway permissions are values of the
  generated `PluginRight` enum, a group, an access and a reach
  ([rights by group](plugin-rights.md)). What the
  person turned off is owned by the store (`installed_app_setup.turned_off`),
  because a revoked credential cannot hold it; `issue_credential` issues
  the package's requests less that set, so each credential's binding is a
  derived copy. Desktop permissions (local code, notifications, tray) stay
  in the launcher's `grants.json` under APPGRANT; the setup sheet is the one
  place both are asked, and it writes each to its own owner: the computer
  is handed what was left on (`installed_app_accept`) and grants only what
  the verified bytes ask for, so the page can narrow a grant and never
  widen it. The sheet replaces the system's Install dialog (Saurav,
  2026-12-20, decision card "Sheet replaces the dialog").
- The app principal is the existing `app:<hash>` with its gate
  (`AppPrincipalGate`) and its end (`AppPrincipalTeardown`).
  `AppSetupGrants` is a separate model that composes with both: it holds the
  setup steps, the generation, updates and team block, and abstracts the
  gate to one holder and the end to one step.
- A permission change or an approved update revokes the app credential
  (today's `revoke_all`) and issues a new one with the accepted set; the
  store's generation counts these for the audit. Revocation alone decides
  whether a credential is current; the model's generation stands for it.
- Cedar alone decides what an app may do and whether a version installs.
  The credential's accepted rights, the source domain and the
  version's signature result are attributes of the app entity; the
  organization's approvals and domain blocks are inputs to the same policy,
  never a second decision.
- The person acting is the one the session names; no call carries it.
- Trust belongs to each version: compiled into Nessa (made by Nessa), a
  version the person's organization approved (approved by your team),
  anything else (local app). A team app's version the team has not approved
  is a local version.
- An update is `plugins.update`: a new version of an installed, live app (the
  package names it). Cedar's `app_version.*` gives the new version's trust,
  as for an install; whether it asks for a new permission is
  `nessa_apps_core::update::widens` over the names of what each version asks
  for, in Nessa (`requestedCapabilities`) and on this computer (`desktop`,
  local code included): anything the installed version did not ask for is
  new, so a dropped permission asked for again is new too. `update::decide`
  takes the installed trust, the new trust, the verifier's result and that
  answer: a version installs on its check alone only if both trusts are
  made by Nessa or approved by the team and it widens nothing; a blocked
  version is refused before anything is recorded; anything else asks again.
  An update keeps the trust the app was installed under, so every version
  of an app installed as local asks again, even one the team approved. The
  signature check is the verifier's digest check: a
  package that fails it is refused as invalid before trust is asked.
- An update that asks again changes nothing and is recorded as asked. The
  answer carries the version's review and what is off unless the person says
  otherwise: what they have off now that it still asks for, and what it newly
  asks for that reaches everywhere (APPRIGHT-004); the desktop shows the setup sheet again ("Update
  <app>"), opened with those off and with the computer asks the person has
  off, and with no sidebar switch (where the app sits stays as it is). The
  person's Update sends `plugins.update` again with the reviewed digest and
  what they left off; Cancel sends nothing. An update that installs, on its
  check or the person's yes, takes the change lock, records the request,
  revokes the app's credentials and fences and stops its chats (as a
  permission change does), then replaces the bytes and what is off in one
  store write that keeps the install id, the project, the setup
  step and the sidebar place and bumps the generation, then records it
  updated with the generation. A revoke or store write that fails is
  recorded failed and the old bytes stay; a request that cannot be recorded
  is not made. An update to the bytes already installed is answered as
  updated and recorded again, so a retry whose record was lost writes it.
  The host's computer grants are written again for the new digest: an
  update on its check keeps what was granted; one the person approved
  grants what they left on. Rejected: folding updates into `plugins.install`
  (an install refuses another version of an installed app, and its
  choices are a new install's), and keeping the sheet's sidebar switch on
  an update (the person moves the app in Settings).
- Placement reuses today's slots (`docs/design/mounted-apps.md`): the
  manifest's `views` say whether one belongs in the sidebar
  ([APPPANE-001](../desktop/app-panes.md)), and the existing `set_mounted`
  path records what the person accepted. Every app's own project is listed
  under Projects, so "seen in projects" needs no slot.
- The project takes an id derived from the install id, so a retried step
  finds it and a reinstall gets a new one. Setup makes no conversation: the
  first chat starts when the person opens the app (Saurav, 2026-12-20). A
  project kept from an earlier attempt is reused only when it was made for
  this install, even if the project defaults changed since.
- The gateway picks the app project's agent and model when it makes the
  project; the app can't choose them. The person changes both later in
  Project settings › General, like any project's
  ([project-defaults.md](project-defaults.md), PROJDEF-001..004).
- The frame bridge is a relay, not a second decision. The desktop binds each
  mounted frame to one app id and counts the documents the sandbox proxy pins
  in it; a call from a document that has gone is dropped, and an answer for
  it is never posted to the one that replaced it. The desktop sends the call
  on the app's own session (`plugins.issueCredential`, held in the window, never
  posted into the frame), so PLUGIN-012 holds unchanged: the person's own
  session never calls as the app. Which methods run is Cedar's, through the
  same `app_call.*` policies a server app meets. Rejected: a person-session
  method that names an app and runs as it, which would make the person's
  session a second way to act as the app and a second admission path.
- A mounted page cannot make the window hold more than a bounded amount of
  its work. At most `pendingLimit` calls (16, the same bound the MCP app
  bridge in `widgets/app/application/bridge.ts` puts on an app's requests
  waiting on the host, so one number owns it) are outstanding per app frame,
  counting those waiting for the session and those sent and not yet
  answered, and their ids, methods and params together hold at most `retainedBytesLimit`
  (8 MiB of JSON, UTF-8; each message alone is already bounded by
  `messageBounds`, which bounds one copy, not the sum). A call past either
  bound is answered at once `too_many_requests` and nothing of it is kept
  (`model/frame-bridge.ts`, `OutstandingCallsStayWithinTheirBounds`). The
  check is O(pendingLimit) time per call and the held state O(pendingLimit)
  calls, so a flood costs linear work, not quadratic.
- One app session per app in a window. Issuing an app's credential revokes
  the one it held (`issue_credential`, "revoking any it held before"), so
  two frames that each issued one would end each other's session. The
  window keeps one share per app id (`model/app-session-share.ts`): the
  first frame that has a call to send issues the credential and opens the
  session, later frames join it, and it is closed when the last frame goes.
  A session opens only for a call, never on mount, so two windows mounting the
  same app (a second desktop window, or a phone once it mounts apps)
  can supersede each other only call by call: the superseded window's owed
  calls are answered `app_session_closed` and its next call issues again. A page's
  client asks again by itself where that is safe, three times at most
  ([PAGECLIENT-010](plugin-client.md)), so it never loops. A session that only lost its
  connection is kept: the calls that were out are answered `app_session_closed`, and
  new ones wait until it is back. An ask for a tab changes nothing, so the window asks
  that once more by itself ([APPTAB-008](../desktop/app-tabs.md)). A session whose client closes before the window hears its
  close (a credential superseded while it connects) ends its opening: the
  frames waiting on it are answered `app_session_closed` and the next call
  issues again (`NeverOpenOnAClosedClient`). A dynamic app is never mounted (`dynamic_standalone_only`),
  so the standalone launcher's credential and the bridge's never meet.
  Rejected: a credential per frame (each mount ends the last one's session)
  and letting the gateway keep several live credentials per app (it would
  widen PLUGIN-002's one-credential-per-generation).
- The page names its call as `{jsonrpc: "2.0", id, method: "nessa/call",
  params: {method, params, atLeastMs?}}`, `method` an app session method and
  `atLeastMs` how long the call may take when that is longer than the window
  would wait; the answer is
  JSON-RPC's `result`, or `error` with code -32000 and the gateway's refusal
  code (or `app_unavailable`, `app_session_closed`, `invalid_request`,
  `too_many_requests`, `request_too_large`) as
  its `message` and `data.code`, with the gateway's own `data.message` and
  `data.details` when it gave them. `data.applied` says whether the call may have
  happened, `no` or `unknown`. A page does this through the client Nessa
  puts in it ([plugin client](plugin-client.md)). `nessa/forget` `{id}` gives a call or
  a `nessa/open` up. The window drops it without an answer if it was not sent yet, and
  answers one that was. The window tells each document the app's
  own project, from `plugins.list`, as `nessa/app-context` `{projectId, view, place, at}`,
  since an issue call names its project. It tells a document only after that
  document says it listens, `{jsonrpc: "2.0", method: "nessa/ready"}` posted
  once its listener is in place, and again whenever the project changes: the
  sandbox proxy relays to the frame as soon as it makes it, before the
  document's script runs, so a context sent with the document would be lost
  (`model/frame-bridge.ts`, `AListeningDocumentKnowsItsContext`). The relay is `@nessa/client`'s
  `appRelay.call` on the app's session, the answer checked against the
  method's declared result: the window keeps no list of methods an app may
  call, so the manifest's rights and Cedar stay the only ones. Opening something in the
  window is `nessa/open`: the window asks `window.show` on the same session
  first ([APPREF-001](../desktop/app-references.md)).
- Who made an issue is one fact, written once: the issue's `created_by` and
  each entry's author. An app's write is recorded as the person (whom
  the app acts for, `AppCredentialBinding::person`, PLUGIN-021) with the
  app's id beside it (`created_by_app`, `author_app`, store version 9), so
  counts by person still find it and the app is never a person of its own.
- An app's lead conversation is started the way any app chat in its own
  project is (PLUGIN-016): admitted by the `startLead` ask in
  `app_call.shape`, then created by the conversation service as the app, in
  `auto` like every chat an app starts, so the person owns it and its
  `made_for` is the app. The owner's `sessions.create` admission is not
  asked for an app. The lead is created before the issue is filed under
  the app's fence (`create_then_while_unfenced`), so the issue call never
  holds the gate the lead's create waits for. If the issue is then refused,
  the lead is not deleted:
  the app cannot delete a chat in its project, so it stays the person's and
  goes with the project at uninstall. Rejected: a lead owned by the app's
  principal, a second ownership rule beside PLUGIN-016's.
- An app saves an artifact with `artifacts.create {projectId, requestId, name,
  mediaType, content}`: markdown or plain text, at most 8 KiB, sent inline,
  since the app session has no upload route and a study sheet is small; 8
  KiB leaves the whole request inside one 64 KiB frame however its JSON is
  escaped (six bytes for a control character), so a save at the limit is
  answered rather than closing the session. It
  is admitted by `app_call.right` on `artifacts.change` in the app's own
  project; another project takes more
  ([APPRIGHT-010](plugin-rights.md)).
  Each save starts a chat in that project the way a lead is started (as
  the app, `auto`, the person's, `made_for` the app) and records the file
  there as version 1 of a new artifact (`ConversationService::save_for_app`,
  `conversation.act` as the app, so only `app.made_for_act` admits it). The
  bytes are kept as the person's own upload into their chat (begun and
  received like any upload, checked against digest and size), so no hold
  needs a lease. A person's session is refused `artifacts.create`
  (`not_allowed`); people revise and agents publish. Rejected: saving into a
  chat the app names (the page would first have to start and remember a
  chat, which a static app cannot keep). A later version is uploaded, since the
  chat is then known, and Cedar decides `attachment.keep` for it
  ([APPRIGHT-009](plugin-rights.md)).
- Who wrote an artifact is one fact too: the record's actor is the person
  (whom the app acts for, PLUGIN-021, who must own the chat), with the app
  beside them as the record's source (`ArtifactSource::App { app }`). On
  the wire it is `source: {kind: "plugin", plugin}` with `actor: {kind:
  "person", person, surface}`. The artifact store keeps that app with
  the version, and with the artifact when it was made in the app's own chat,
  and the app filter is the
  gateway's (`artifacts.list` `plugin`, with the plugins on offer as `plugins`),
  not the window's: the Library pages, so a filter over the rows already
  drawn would show a short or empty page while the app's artifacts sat
  further down. An app is named as everywhere else in the window
  (`appName`), from its id, so an artifact of an app no longer installed
  still lists under a name.
- App calls are the app session's own methods, those the Product manifest gives
  a `right` ([rights by group](plugin-rights.md)), each admitted by Cedar
  `appCredential.call` (`app_call.*`) on the app's rights, whose work the
  request names and what else it asks for. There is no separate
  plugin method and no MCP server. The one thing agents get is the built-in
  `nessa-records` tools, refused outside the chats of an app that holds
  `records.read` or `records.change` ([plugin records](plugin-records.md)).
  Calls that use the person's GitHub sign-in are made by the host; the token
  never reaches the app.
- Made by Nessa is a compiled list (PLUGIN-018). `nessa_apps_core::shipped`
  holds each shipped version as an app id and the digest of its bytes;
  `nessa-app-package` bundles those bytes with `include_bytes!` and is the
  only reader of them (`shipped_package`, which verifies them and refuses
  bytes that are not the listed digest). The first entry is Student workspace, the package in
  `packages/nessa-client/examples/student-workspace` (one 614 KB page,
  inside the 2 MiB, 8-file profile). The second is Experiments, built in
  nessa-extensions and copied to `crates/nessa-app-package/shipped/experiments`. The third is
  [Side chat](../desktop/side-chat.md), the package in
  `packages/nessa-client/examples/side-chat`. The fourth is [Workflows](workflows.md), the
  package in `packages/nessa-client/examples/workflows`. A shipped manifest names no `source`, so no
  domain block reaches it. Cedar is still the one trust decision: the
  `NessaAppVersion::Version` entity gains `shipped`, true when the version's
  app id and digest are a listed pair, and a `madeByNessa` action that
  `app_version.made_by_nessa` permits when `shipped` holds;
  `app_version.blocked_source` forbids it as it forbids the other two.
  `CedarAppVersionPolicy::new` reads `SHIPPED`; the policy table gives it a
  list of its own, so a row can name a shipped version with a source. The
  gateway's `trust` reads three answers: `install` denied is blocked,
  `madeByNessa` allowed is made by Nessa, `installOnCheck` allowed is team,
  anything else local. That reading moves into `nessa_apps_core::update`
  (`trust_of`) so its proof covers it. A rebuilt Student workspace changes
  its digest; the bundled-bytes test fails until the list names the new one.
- From your team is the approvals with their bytes (PLUGIN-018). Approving
  a version uploads it: `plugins.setVersionApproved` with `approved: true` takes
  exactly one of `package` and `transfer`, verified as `plugins.review`
  verifies, and refused `plugin_review_stale` with nothing kept when its digest
  is not `digest`. `team_approved_packages` (app id, digest, the verified
  manifest) with its files in `team_approved_package_assets`, as
  `installed_apps` keeps an install's, replaces `team_approved_versions`:
  the approvals Cedar reads are its keys, so there is one record of an
  approval, never a list and a copy. The manifest stands apart from the
  files so the catalogue reads manifests only, never 256 packages' bytes,
  and a read verifies the files as an install's load does. A withdrawal
  (`approved: false`, no package) deletes the row and its files. It stays bound by `MAX_APPROVED_VERSIONS` (256) and each
  row by the package profile, so the table holds at most 256 × 2 MiB; the
  catalogue's one frame (below) is normally the tighter bound and refuses
  an approval first. "Your
  team" is this gateway's store, as in PLUGIN-006. A version 4 store's
  approvals hold no bytes, so opening it drops them (alpha: stores reset);
  an admin approves again with the package. The upgrade keeps each dropped
  approval in `team_approvals_dropped` until the gateway records it
  (`settle_unrecorded` at composition: `app_team_approval` phase
  `dropped`, cause `store_upgraded`, initiator the system), so a record
  that cannot be written is tried again at the next start rather than
  lost. Each drop is kept with the store version that dropped it, and its
  operation id is that version, the app and the digest: one recorded again
  after a crash is the same record, and a version approved again and dropped
  by a later step is another. Approving or withdrawing a version first
  settles its drops, so no `dropped` follows a later approval. Team MCP
  servers, hooks and issue providers are not part of this catalogue.
- What a block leaves unfinished (PLUGIN-006). Admission asks Cedar, rather
  than the gateway resuming an unfinished sweep when it starts. A sweep acts
  as the admin who asked, needs the conversation service, and can fail
  again, so resuming one leaves a window at every start and each time it
  fails; the credential alone would decide until then. Asking
  `app_version.*` at sign-in, on each request and at the session's recheck
  leaves one decision and no window, for one manifest read and one policy
  check a request: admission asks only `install`, whose denial is the block,
  and a session opening asks it once before Cedar is asked which methods to
  offer. An issue call that finds the issue's real project asks Cedar's
  `appCredential.call` again for that project, not the block; an answer it
  can't give is `unavailable`, not a refusal. A project refused there is
  journalled `denied` with the call's method, and so is any call answered
  `not_allowed`. A session or call it refuses is journalled `denied` like any other
  denied call, naming the method asked, or `connection.authenticate` or
  `session.recheck`; a refused sign-in is journalled `refused` as the app's,
  with `plugin_blocked` or `plugin_not_installed`. The sweep still revokes, stops and removes: it is
  cleanup, not the guard.
  `nessa_apps_core::setup::admitted(blocked, ended)` is asked for setup,
  updates, credentials and sessions alike.
  Store version 6 keeps three facts, each written with the change it
  belongs to:
  - `app_endings` (app id): a teardown from before it erases anything until
    its outcome is recorded, with its operation, request, admin or person,
    and the blocked source when a block caused it. `removed` turns true in
    the write that deletes the installed row. It is the pending record of
    `team_approvals_dropped` for removals, and `settle_unrecorded` at
    composition settles them all, trying every one and then answering the first
    error, so one that cannot be recorded holds up no other. The outcome's operation id is the teardown's,
    so one recorded twice after a crash is one record. An app whose
    credentials could not be revoked is not marked: nothing of it is gone.
  - `team_source_requests` (organization, admin, request id): what a stored
    rule change asked and whether it is unfinished, finished or replaced,
    written with the rule. Storing the opposite rule for a source turns that
    source's unfinished requests `replaced` in the same write, whoever asked
    them, and they stay so when the first rule comes back.
  - `team_block_ended`: the apps a request ended, written with each
    removal. Requests are kept as long as the audit's records of them: a
    forgotten one could be applied again.
  Version 6 also drops approvals of packages with no source, which Cedar no
  longer vouches for, through `team_approvals_dropped` like version 5's. An
  installed app with no source loses the team's trust in the same step: its
  row turns from team to local, so its next version asks (PLUGIN-005), even
  one that names a source and is approved. That step also writes the change
  to `installed_trust_lowered` (app id, install id, package version, the trust
  before, the store version), kept until the gateway records it like a dropped
  approval: `app_trust` phase `trust_lowered`, before `team`, after `local`,
  cause `store_upgraded`, initiator the system. Its operation id is the store
  version, the app and the install, so one recorded again is the same record.
  Installing, updating or uninstalling the app settles it first, so the record
  is neither lost with the app nor written after its version changes. When it
  can't be recorded, an install or update changes nothing; an uninstall still
  revokes the app's credentials and ends its conversations, then answers
  `audit_unavailable` and keeps the app installed for the retry.
  `nessa_apps_core::source_request::next_step` decides a request, under the
  change lock:

  | Held under this id | Step |
  | --- | --- |
  | Nothing | Apply: store the rule and the request, sweep, record |
  | The same ask, finished | Answer what it ended; nothing recorded or changed |
  | The same ask, unfinished | Resume: sweep, record |
  | The same ask, replaced by a later rule | Refuse `request_reused` |
  | Another ask | Refuse `request_reused` |

  Whether an approval would vouch for a version is asked of Cedar too (would
  it be `installOnCheck` with only this approval?), so approving and
  reviewing never disagree about a package with no source.
- The catalogue is one read, `plugins.listCatalog` (no params, granted
  `plugins.manage` as `plugins.list` is). Each entry is `{appId, name,
  packageVersion, digest, description, trust, requestedCapabilities,
  desktop}`: `trust` is `nessa` or `team` (`PluginCatalogueTrust`) as Cedar
  answers it now; a version Cedar answers blocked is left out. `name` and
  `description` come from the shipped list for a Nessa version; a team
  version has no manifest field for either, so its name is its id and it
  has no description. Its parts are what it asks for in Nessa
  (`requestedCapabilities`) and on this computer (`desktop`). A version
  both shipped and approved is listed once, as Nessa. An installed app is
  left out, except for the shipped version it could update to (PLUGIN-020).
  The answer is one frame: an approval is refused
  `plugin_rule_limit_reached` when the catalogue with it would not fit, counting
  `MAX_SHIPPED_VERSIONS` (8) shipped versions at their largest, however few
  this Nessa ships, and every approval with the new one, installed or
  not, each asking for everything (`catalogue_fits`, as `listing_fits`
  bounds installs). The room kept for shipped versions means a later Nessa
  that ships more still fits a full store. That leaves room for about 100
  approvals with the longest ids and versions and about 175 with the
  shortest, so the frame, not 256, is normally what a team reaches; the refusal is recorded `failed` like any approval
  that is not kept. `plugins.getCatalogPackage {appId, digest}`
  answers `PluginPackageResult` for a listed entry the way `plugins.getPackage` answers
  an installed app (inline or a transfer), and `plugin_not_installed` for
  anything not listed.
- Update is not a new path either (PLUGIN-020). The offer is told by digest,
  not by comparing versions: a version is any text its author wrote, so
  "newer" is not something Nessa can read from it. An older Nessa on the same
  data would therefore offer its older version; the page names the version
  and nothing installs unasked. A team's versions are not offered as updates:
  a team can approve several at once and nothing says which is meant to
  follow which.
- Add is not a new install path. The window reads the entry with
  `plugins.getCatalogPackage`, shows the setup sheet from its review (trust tag
  included), and on the person's yes sends `plugins.install` with that package
  and the reviewed digest, as it does for a page it was handed. Trust is
  decided again at install, so the ordering is:

  | Between catalogueRead and install | Result |
  | --- | --- |
  | Nothing changes | Installs under the trust the sheet showed |
  | Approval withdrawn | Installs as local; the answer's trust is what the window shows |
  | Source blocked | Refused `plugin_blocked`, nothing kept |
  | The app installed by another window | Refused `plugin_exists`; with the same bytes and the same choices it is answered as that install, as any retry is |

  Uninstall puts the app back in the catalogue on the next read.

## Requirements

- **PLUGIN-001**: Only bytes whose digest was approved ever load; a swapped file is refused at load. Extends `plugins.install(reviewed_digest)` and APPGRANT-001 to updates.
  Required scenarios: setup-runs-approved-bytes, swapped-asset-refused
- **PLUGIN-002**: An app call runs only if it was admitted while the app was installed, under the current generation, with a credential issued at that generation; a grant change waits for admitted calls to land, then reissues the credential.
  Required scenarios: granted-call-runs, revoke-between-send-and-run, stale-credential-refused
- **PLUGIN-003**: Setup is the only ask. After it, opening tabs, starting chats in the app's project, opening an issue with an agent lead, saving artifacts and notifying never ask again. Of what a plugin changes in its own project, only an artifact can be deleted, with `artifacts.change` ([APPRIGHT-009](plugin-rights.md)). A static app's page reaches these through the frame bridge: the desktop hears a call (`nessa/call`) only from the frame it mounted for that app, while the same document is loaded there, and sends it on the app's own session; the page never holds the credential, and the gateway's Cedar `appCredential.call` alone decides whether the call runs. An issue that asks for an agent lead (`startLead`) runs only in the app's own project and only when the person left both `issues.change` and `sessions.change` on. An app saves an artifact (`artifacts.create`) in its own project when the person left `artifacts.change` on, and elsewhere as APPRIGHT-010 says; each save starts a chat there that the person owns, made for the app in its own project, and records the file as version 1.
  Required scenarios: get-help-without-asking, save-study-sheet-without-asking, lead-only-in-own-project, save-in-own-project, frame-heard-only-from-its-document, get-help-from-the-page
- **PLUGIN-004**: The setup sheet lists normal permissions one line each, folds them into groups past five, and shows every critical permission (run programs on this computer, read all your chats, use all your chats, read issues in all your projects, read and open issues in all your projects, read all your artifacts, use all your artifacts, see what is open in the window, arrange the window, see computers and cloud boxes, manage them, read all your terminals, run commands on this computer in one, see whether voice calls are set up, start voice calls on your key, see who the person shares with, share their chats and projects, see rented machines, rent machines with their money, see all tokens and spend, change cost limits) as its own card with the app's reason, never folded. APPGRANT-003/004 ask on this sheet.
  Required scenarios: small-app-flat-list, big-app-grouped, critical-cards-always-open, sheet-every-step, cancel-keeps-nothing, sheet-writes-each-owner
- **PLUGIN-005**: Every sheet carries one trust tag: made by Nessa, approved by your team, local app, or blocked by your team. A blocked app can't be set up. A version installs on its signature check alone only if Nessa made it or the team approved that version and it asks for no new permission; every other version, and every local app's, asks again. A new permission is anything, in Nessa or on this computer, the installed version did not ask for. An update that asks again installs nothing until the person answers the setup sheet shown again; an update that installs keeps the app's install, project and setup, revokes its credentials and stops its running chats first, and moves its generation.
  Required scenarios: trust-tags, blocked-cannot-set-up, local-update-asks-again, wider-update-asks-again
- **PLUGIN-006**: Organization admins approve app versions and block apps by source domain; Cedar decides both. Who may approve or block is Cedar's `plugins.manage` (an active admin); whether a version may be installed, set up, issued a credential or admitted on the one it holds, and whether the team vouches for it, is Cedar's `app_version.*` over the stored approvals and blocks. An approval names an app and the digest of one version's bytes, and holds those verified bytes (PLUGIN-018). A package's source is the domain its manifest names (`source`); a package that names none is a local app, which no block reaches and no approval vouches for: approving one is refused (`plugin_source_missing`) before anything is recorded. A block names a domain and covers every source under it (`eu.apps.example.com` lies under `example.com`, `badexample.com` does not), and beats an approval. A blocked version is refused before anything is recorded. A live app whose source becomes blocked is ended through the teardown uninstall uses, audited with the block as its cause; from the moment the block is stored the app gets no credential, no setup step and no admission, on a session already open or on a credential it still holds, and that holds across a gateway restart; a retry of the block finishes the teardown. A teardown, for a block or an uninstall, is marked before it erases anything, and the mark goes only with the installed row: an app half removed gets no credential, setup step, update or admission even after the block is lifted, until uninstalling it (or a new block) finishes. The row's removal and the outcome it still owes the audit are one write; an outcome whose record could not be kept is recorded when the gateway next starts, or before the app is installed, uninstalled or its source ruled on again, once, with its own cause and initiator. A block or unblock is one request by one admin: once finished, asking it again answers what it ended and changes nothing; before it finishes, asking again finishes it only while the rule it set still stands. One another change has replaced since, or whose id was used for another domain or answer, is refused (`request_reused`), so no retry undoes a later rule. The block's teardown revokes each app's credentials under a key derived from the block's request id and the app, so one block reaches many apps and a retry of it answers from each app's receipt. A teardown that fails does not stop the sweep: every app the block reaches is tried, and the block's record, and its answer, names every app the request ended, over all its tries, and a failed one the apps that failed; an app whose row was removed before its last record failed is named in both. Every installed app is listed with its source, version and digest.
  Required scenarios: team-approves-version, team-blocks-domain, block-ends-live-app, registry-lists-source, blocked-app-admitted-nothing, half-removed-stays-refused, retried-block-answered, removal-outcome-kept, approval-needs-source
- **PLUGIN-007**: An app may ask for the sidebar top row (a view whose `places` lists `sidebar`, APPPANE-001); the sheet shows it, accepting sets the existing mount, and the person can move it later.
  Required scenarios: slot-top-row, slot-none-project-only, place-accepted
- **PLUGIN-008**: Setting an app up makes one project for that install, shown only as the app itself ([SPACE-006](../issues/spaces.md)), and starts no conversation; a retried setup finds the same project; a reinstall makes a new one.
  Required scenarios: one-project-per-install, retried-setup-same-project, reinstall-new-project
- **PLUGIN-009**: An app reaches only its own project unless it was granted reading all chats (`sessions.read.everywhere`) or using all chats (`sessions.change.everywhere`), which [full chat access](plugin-chat-access.md) defines. Its issue calls stay in its own project, where a missing issue or parent is refused just as one in another project is and a list's head counts only the issues it was shown, unless the person granted it issues everywhere (`issues.read.everywhere`, `issues.change.everywhere`) and Cedar admits that reach; an organization policy can forbid it.
  Required scenarios: own-project-only, granted-read-others, issues-own-project-only, granted-all-issues
- **PLUGIN-010**: Artifacts and issues an app makes name the app and the person; the Library lists them under the app's name. An issue or timeline entry an app writes records the app's id and the person it acts for (PLUGIN-021), and reads on the wire as `{kind: "app", id: <app id>, person: <principal id>}`. An artifact an app saves records that person as its actor, only when they own the chat, with the app's id as its source, and reads on the wire as `source: {kind: "app", app: <app id>}` beside `actor: {kind: "person", person: <principal id>}`; the window shows its writer as "<app> for <person>". Saving lists the chat made to hold the artifact, titled with the artifact's name, so the Library shows the artifact and opens it there. The Library's App menu lists every app that saved the newest version of an artifact the person can read, by its name, beside Type and From, and choosing one lists only that app's artifacts. Each Library row carries `app` when an app saved its newest version; `artifacts.list` takes `app` (an app id) and narrows the admitted rows to those the app saved; a first page names `apps`, the app ids of every listed artifact that passes every filter of the ask but `app`, counted as `kinds` is (LIBRARY-011) and named when `kinds` is, unless more than `artifact.library_apps` (64) would be named. `kinds` likewise honours `app`. The window offers "Any app" and the apps every computer named once every one has answered its first page, the chosen app always; when a computer answered without `apps`, the apps of the rows drawn; and no App menu when there is nothing to offer.
  Required scenarios: artifact-by-app, issue-by-app, library-filters-by-app, library-app-menu-offers-apps-that-exist
- **PLUGIN-011**: Uninstall ends the app through AppPrincipalTeardown and also removes its project and the conversations started in it, under the app's gate, so a reinstall starts with a new project and none of the old chats. A placement left by a create that never wrote its chat is let go, with every create held off, before the project goes. A folder Nessa made for the project is let go once the project is gone; if that fails, a retry of the uninstall lets it go even though the project row is already removed.
  Required scenarios: uninstall-leaves-nothing, reinstall-starts-clean
- **PLUGIN-016**: An app starts chats in the project made for its install and lists and acts on them (send, steer, read) because the chat's project was made for it; the person owns every such chat, so it is listed and controlled like the rest of the project. Each such chat, whoever started it, still counts as the app's own work: its kept count, its running limit (across a restart too) and a stop of its work include it, the chat of a workflow's step it began too ([WORKFLOW-036](workflows.md)); only uninstall's removal of the project deletes it, never the app's own delete. An app reaches no chat in any other project this way, and drives one with full access only with `sessions.change.everywhere`.
  Required scenarios: app-starts-chat-in-own-project, app-lists-own-project-chats, app-acts-on-own-project-chat, app-refused-other-project-chat, project-chats-count-toward-app-limits, restored-project-chat-work-counted-and-stopped
- **PLUGIN-012**: An app's methods are reachable only from its own session (its own credential); agents and other apps can't call as it.
  Required scenarios: agent-cannot-call, other-app-cannot-call
- **PLUGIN-013**: A setup that stops at any step resumes from its recorded step, never shows the app half made, and finishes.
  Required scenarios: setup-crash-resumes
- **PLUGIN-014**: Setup, grant change, update, block and uninstall write the apps audit as the audit standard requires, with the generation.
  Required scenarios: audit-every-transition
- **PLUGIN-015**: Secrets and host tokens never enter an app's frame.
  Required scenarios: frame-gets-no-secret
- **PLUGIN-017**: Settings › Plugins is one read model over both tiers. It lists every installed app (the installed apps listing, `plugins.list`) and each registration the window can read today (the gateway's MCP servers, `mcpServers.list`; each agent's own hooks, `agents.list`; this computer's sign-in cookie helpers), one card each with its tile, name, kind and state, read through the owner's existing client and never kept or changed here. Servers stored under one name are one card that names each. When the person has more than one workspace, an MCP server's card, and the control that adds one, name the workspace the window is in, since that gateway holds them. Each card's state is said in its owner's words (an MCP server's as Settings › MCP servers says it: where it runs, its authorization, "Not offered" when switched off, how many servers share a name; hooks On or Off as their switch). A source still being read or that could not be read says so in place of its cards, in its owner's sentence where the owner has one (an MCP server list refused to a non-administrator, too large to show, or not answered); a gateway not managing MCP servers has none to list, and one this window has no way to read is left out, so a partial list never reads as whole. "Nothing installed yet" is said only once every source is read. Before any answer, and when a source is replaced, a source this window has is being read: a replaced source's cards are never drawn. Search narrows the cards by name, kind and state. A card has no menu: pressing it opens its page: its breadcrumb and name take the place of the Settings page title, then its author and its parts by kind with their counts, each on a tile (an installed app shows its settings in place of parts). Opening a page puts focus on its name, and its way back returns focus to the card it was opened from. A page whose card leaves the listing closes, and does not open again when the card comes back. Choosing Plugins again, from the sidebar or a search result, goes back to the list and gives Settings its page title back, leaving focus where the person put it. An installed app is settled on its own page (PLUGIN-022). The page of every other card has one way on, the settings page that owns it today (MCP servers, Native hooks, Browser).
  Required scenarios: lists-every-owner, unread-source-said, one-name-one-card, search-narrows, page-follows-the-listing, opens-its-owner, focus-follows-the-page, chosen-again-lists, server-names-its-workspace
- **PLUGIN-018**: Settings › Plugins offers what the person could add, below Installed: "Made by Nessa" lists the versions compiled into Nessa and "From your team" the versions this gateway's admins approved, read through one gateway method, `plugins.listCatalog`, each version once, a version both shipped and approved as Nessa's, and no installed app except to update it (PLUGIN-020). Every approved version names a source (PLUGIN-006), so each reviews as approved by the team wherever it is shown. A version is made by Nessa only when its app id and digest are a pair on the shipped list, and Cedar's `app_version.*` decides it, as it decides team and blocked; no version is ever both made by Nessa and blocked, and a blocked version is not offered. Approving a version stores its verified bytes, refused with nothing kept when they are not the approved digest; the stored approval is the one record Cedar reads, a withdrawal removes its bytes, and an approval the catalogue's frame could not hold is refused. A card not installed shows a + in place of the chevron and opens its page like any other, with no control of its own; its page has Add in place of Try now; Add reads the version (`plugins.getCatalogPackage`), opens the setup sheet with its trust tag, and installs through `plugins.install` with the reviewed digest; the app then shows under Installed and not in its section, and a page opened on it becomes the installed app's page. Closing the setup sheet returns focus to the control that opened it; when that control went with the card, focus goes to its page's name, or to the app's card under Installed when the person went back meanwhile. A window that cannot install apps shows a chevron in place of the + and no Add, and says where plugins are added. The catalogue is a source like the others: being read, unread in its own sentence, or its entries, and a replaced catalogue draws nothing.
  Required scenarios: shipped-is-made-by-nessa, shipped-never-blocked, approval-keeps-bytes, approval-digest-mismatch-keeps-nothing, withdrawal-drops-bytes, catalogue-leaves-out-installed, catalogue-fits-one-frame, catalogue-read-listed-only, add-through-setup-sheet, catalogue-unread-said
- **PLUGIN-019**: An installed plugin's page in Settings › Plugins shows what it asked for in Nessa and whether each is on, as the setup sheet draws them: critical ones each on a card of their own, never folded, the rest one line each. The gateway answers it for one plugin (`plugins.getPermissions`), from the installed package's requests and the store's `turned_off`, and is the one owner of both; the installed apps listing does not carry them, so it holds as many apps as before. Every permission the installed version asks for is listed; one turned off that this version does not ask for is not in the answer. A switch changes one permission and what goes with it ([APPRIGHT-004](plugin-rights.md), `plugins.setPermission`) and shows the gateway's answer, never a guess: while a change is on its way that switch waits and no second change is sent. It is one change to an app like any other (PLUGIN-022), so the switches rest while another runs, and a change that failed says so and leaves the switch as the gateway last answered. A change ends the plugin's sign-ins and stops the chats it is running, on or off, and the page says so before the switches. A page of the plugin that is already open is refused while its permission is off and works again once it is on, also when that was its only one. A plugin that runs its own program on this computer is handed a new sign-in after a change, and one is issued each time Nessa starts it, since the gateway may have ended the kept one from another window. Started from the computer's own menu it uses the one it holds; when that one has ended, Open in Nessa gives it a new one. A sign-in is issued for one version by its digest, and a program is handed one only once that version is in its place, so an earlier version never holds the sign-in of a later one. A change the gateway refused without touching anything leaves the program as it was. Pressing Stop wins over any restart a change still owes. When that new sign-in could not be handed over, the page says so apart from the change, which stands, and offers to try again, which also opens the program again if it was running. A plugin that asked for nothing says so. Permissions that could not be read say so in place of the switches, never as off, with a way to read again. What it asks for on this computer is read apart, so neither waits for the other. What it may do on this computer stays with the computer (PLUGIN-004) and is not changed here.
  Required scenarios: page-shows-what-is-on, critical-never-folded, off-ends-its-reach, on-again-gives-it-back, one-change-at-a-time, failed-change-keeps-the-answer, unread-is-not-off, asked-for-nothing, not-asked-for-refused
- **PLUGIN-020**: An installed app Nessa made is offered the version this Nessa ships. `plugins.listCatalog` also lists the shipped version of an app that is live, not being removed, was installed as made by Nessa and is held at another digest, and says in `replaces` which version that is; no other installed app is listed, so a team version, a local app and an app whose setup has not finished are offered nothing. The offer is never drawn as something to add: the app's card under Installed says "Update available" and its page names the version and has Update. Nothing updates until the person presses it. Update reads the version (`plugins.getCatalogPackage`) and sends it to `plugins.update`, which decides as for any update: it installs on its check, or asks on the setup sheet first when the version asks for more. The app keeps its install, project, place, permissions turned off, chats and records; an answer still running in one of its chats stops, and the page says so before it is pressed. A refused update is said on the app it was for, and the installed version stays; an update whose answer was lost is said too, even when it turns out to have landed, since this computer's part was not done. Only a version no longer offered is not said once the app stopped offering it. A window that cannot install apps says where to update.
  Required scenarios: shipped-version-offered, only-nessa-made-is-offered, updates-in-place, update-pressed-not-automatic, update-refusal-said
- **PLUGIN-021**: An app belongs to the gateway's owner, not to the sign-in that installed it. Whichever of the owner's sign-ins installs it, sets it up or issues its credential, it is one app that acts for one person: the owner as their window and phones list them (`LocalCredentialStore::catalogue_owner`: the desktop window's identity, or the owner's own when the gateway has no window). Its project and every chat it starts there are that person's, so a sheet it saves shows in the window's Library, and its issues and artifacts name that person. The credential's record still names the sign-in that approved it, and each apps audit record the sign-in that acted. Any of the owner's sign-ins uninstalls it, and the project goes with it whichever sign-in it was kept for; each deleted chat records that person, the only one who may delete it, with the credential that asked, and the apps audit names the sign-in that asked. An app set up before this rule from the owner's own sign-in keeps its project there, where the window cannot save to it; it is uninstalled and installed again.
  Required scenarios: one-app-every-sign-in, one-project-every-sign-in, any-sign-in-uninstalls
- **PLUGIN-022**: An installed app's page in Settings › Plugins is where the person settles that app, and nothing in Workspace does. The page says who the app is by, its version, and the chats it keeps and runs. It opens or stops the app, shows it in the sidebar or takes it out, turns on and off each thing the app asks for, in Nessa (PLUGIN-019) and on this computer (in the setup sheet's words, and only what it asks for), and uninstalls it. Uninstall says first that the app's project and chats go with it, and does nothing until the person says yes. An app whose setup did not finish says so and offers only Uninstall. One change runs at a time over all apps, adding one included (until the app holds its credential) and updating one Nessa made (PLUGIN-020); a permission turned on or off is over once the gateway answered, and the new sign-in it owes is handed over in turn with whatever else the app is asked to do, and a change still runs after the person leaves Plugins: while one runs, the controls that would start another rest, and one asked for is not started. A change that fails says why on the page of the app it was made to, or on that app's card in the list, or under the list once the app has gone; the next change clears it, and so does going to another page once it was shown. One that fails while Plugins is not shown, a permission refused after its page was left, and an app that couldn't be taken out of the sidebar from its own menu are told in a notice that names the app. An answer from a gateway since replaced changes nothing, in the window or on this computer: nothing is placed, opened or removed for it. When the app is uninstalled its page closes, and focus that went with it, or with its card, goes to the search. Nothing in Settings makes an app from a form: an app comes from the plugins offered (PLUGIN-018), from its folder (PLUGIN-023) or from a page an agent made. Keys for programs outside Nessa are in Settings › Advanced (OUTKEY-001).
  Required scenarios: told-after-leaving, app-page-settles-it, one-change-at-a-time, refusal-names-its-app, uninstall-asks-first, no-new-app-form, replaced-gateway-changes-nothing
- **PLUGIN-023**: A person at the desktop app can add an app from its folder: Settings › Plugins, Add, App from a folder. The host asks for the folder in the system's dialog and reads only what `manifest.json` names, refusing a path that resolves outside the folder and reading no file past the size the manifest gives it; the bytes go to the gateway, which reviews them like any other package, so it decides the digest, the trust and what the setup sheet asks. An app not installed goes through the setup sheet and `plugins.install`; an app already installed goes through the update every app takes. Closing the dialog changes nothing. An app already installed whose setup did not finish is not updated: the page says to uninstall it first. A folder that holds no whole app is refused in words that tell a missing or unreadable manifest, a missing file, a changed file, an app too large and an unreadable folder apart. It is one change to an app like any other (PLUGIN-022), and a gateway replaced while the dialog is open is asked nothing. A window that cannot open the system's dialog offers only adding an MCP server.
  Required scenarios: folder-through-setup-sheet, folder-updates-installed, folder-refusal-said, folder-unfinished-said, replaced-gateway-changes-nothing
- **PLUGIN-024**: A person who has never written a plugin gets from an empty folder to a page that works in Nessa by following [Your first plugin](../../../docs/guides/your-first-plugin.md), and to a changed version of it. The story takes every file and command of its three steps from that page, and presses the buttons it names.
  Required scenarios: guide-from-an-empty-folder
- **PLUGIN-025**: An app's page in Nessa's window looks like the page of the window it stands in: Nessa hands it its own font files, as data that needs no network, as `--background` the color of what the page stands on, and as `--nessa-page-ground` a see-through one, for a page that lets the window's light through. All follow the theme that is on. A page uses them by naming them; one that brings its own font or color keeps it.
  Required scenarios: same-font, same-ground

## Model rules

- PLUGIN-001: `gateway-app-setup-grants#ApprovedBytesOnly`
- PLUGIN-002: `gateway-app-setup-grants#AdmittedUnderCurrentGrant`
- PLUGIN-005: `gateway-app-setup-grants#LocalUpdateAskedPerson`, `gateway-app-setup-grants#NoSilentWidening`;
  the Kani proofs
  `proof_plugin_005_install_without_asking_only_when_vouched_signed_and_not_wider`
  and
  `proof_plugin_005_an_update_widens_exactly_when_it_asks_something_not_asked_before`
  (`nessa-apps-core`, `update_proofs.rs`).
- PLUGIN-006: `gateway-app-setup-grants#BlockedLeavesNothing`; the `app_version.*`
  policy table and mutant check in `nessa-app-package`
  (`tests/cedar/app_version_table.rs`); the Kani proof
  `proof_plugin_006_every_domain_of_a_source_is_a_source_it_ends_with`
  (`nessa-apps-core`, `source_proofs.rs`), and
  `proof_plugin_006_a_blocked_or_half_removed_app_is_admitted_nothing`
  (`setup_proofs.rs`) and
  `proof_plugin_006_a_request_already_held_never_changes_the_rule`
  (`source_request_proofs.rs`, `u8` domains, from any held request and any
  rule), each with a `kani::cover!` per branch; and `spec_plugin_006_*`
  tests (Verification).
- PLUGIN-008: `gateway-app-setup-grants#OneProject`, `gateway-app-setup-grants#LiveHasItsPlace`
- PLUGIN-011: `gateway-app-setup-grants#UninstallLeavesNothing`, `gateway-app-project-chats#NoOrphanChats`, `gateway-app-project-chats#UninstallLeavesNoChats`, `gateway-app-project-chats#OtherProjectsKept`, `gateway-app-project-chats#RetiredNeverLive`
- PLUGIN-016: `gateway-app-project-chats#AppActsOnlyInItsProject`
- PLUGIN-013: `gateway-app-setup-grants#SetupNeverHalfMade`, `gateway-app-setup-grants#SetupFinishes`
- PLUGIN-003, 012, 015: `frame-bridge.test.ts` (TS pure model, every reachable state of
  `src/desktop/installed-apps/model/frame-bridge.ts`): `OnlyTheLiveDocumentIsHeard`,
  `AnsweredOnlyToTheLiveDocument`, `NothingSentOnceEnded`, `AnsweredOnlyWhenOwed`,
  `OnlyACallThatWasSentMayHaveHappened` (of the refusals the bridge itself makes
  for a call it took; a second call under the ID of one still out is refused as a
  call of its own), `NoneOwedWithoutASession`, `OutstandingCallsStayWithinTheirBounds` (two
  controls: past the count, past the bytes), each with a negative control in
  the same file.
- PLUGIN-003, 015: `app-session-share.test.ts` (TS pure model, every reachable
  state of `src/desktop/installed-apps/model/app-session-share.ts`, two
  frames): `OneIssueAtATime`, `OpenOnlyWhileHeld`, `EveryHolderKnowsItsSession`,
  `StaleNewsChangesNothing`, each with a negative control in the same file.
- PLUGIN-017: `plugins.test.ts` (TS pure model, every reachable state of
  `src/desktop/settings/model/plugins.ts` over sources that appear, go and
  fail while a page is open): `ShownPageIsListed`, `EveryReadCardListed`
  (expected from the sources' names, not the cards' ids), `PartialSaysSo`,
  each with a negative control in the same file.
- PLUGIN-022: `app-changes.test.ts` (TS pure model, every reachable state of
  `src/desktop/installed-apps/model/app-changes.ts` over two apps, three
  changes and a gateway that is replaced while one runs): `OneChangeAtATime`,
  `RefusalNamesItsApp`, `LateAnswerChangesNothing`, `EveryEndIsCounted`, each
  with a negative control in the same file.
- PLUGIN-018: the Kani proofs (`nessa-apps-core`, `u8` ids)
  `proof_plugin_018_shipped_only_for_its_listed_digest` (`shipped_proofs.rs`:
  a version is shipped exactly when its app id and digest are a listed
  pair), `proof_plugin_018_made_by_nessa_and_blocked_are_never_one_answer`
  (`update_proofs.rs`, over `trust_of` and every triple of Cedar answers:
  `install` denied is always blocked, made by Nessa needs `install` and
  `madeByNessa` allowed) and
  `proof_plugin_018_020_catalogue_lists_each_version_once_and_an_installed_app_only_to_update`
  (`catalogue_proofs.rs`, over three candidates and an installed app: the
  installed app is offered exactly its shipped version, when it is live, made
  by Nessa and held at another digest; no (app, digest) twice, a pair with a Nessa
  copy is Nessa's, a pair with a blocked copy is absent, every vouched
  version of an app not installed is offered), each with a `kani::cover!`
  per branch;
  the `app_version.*` policy table rows for `shipped` and `madeByNessa`
  (`tests/cedar/app_version_table.rs`) with their mutants caught; and
  `plugins.test.ts` (TS pure model, the catalogue as a fifth source):
  `InstalledNeverOffered`, `EveryOfferedVersionListedOnce`,
  `ReplacedCatalogueDrawsNothing`, each with a negative control in the same
  file.

Eleven negative controls in `scripts/state-docs/probes/app-setup-grants.mjs`
and five in `scripts/state-docs/probes/app-project-chats.mjs` each break one
guard and are caught. `SetupFinishes` has no probe: the probe
runner can't read a liveness counterexample.

## Plan

Cores, bounds and reused parts, before code.

- `nessa-apps-core` (new, zero dependencies, `#[cfg(kani)]` with `u8`
  ids): `SetupSaga::next(step, found) -> Effect`, `UpdateDecision::decide(installed,
  trust, signature_ok, widened) -> Install | Ask | Refuse`,
  `widens(asked_before, asks)`, `Generation::bump` with
  `checked_add`. Time and ids are inputs. The gateway shell is the single
  production caller.
- `src/desktop/installed-apps/model/setup-sheet.ts`: pure grouping (flat up
  to five, groups past five, critical never folded) and the sheet's states,
  checked with `check-reachable.ts`.
- Reused: `InstalledAppStore` and `set_mounted`, `AppPrincipalGate`,
  `AppPrincipalTeardown`, `revoke_all`, `issue_credential` (changed to take
  the accepted set),
  `CedarAppDesktopPolicy` and `grants.json`, the issues provider's lead
  start, `ArtifactSource`, the existing app frame bridge.
- Bounds: one call is one Cedar check, O(1) in installs; setup is 4
  recorded writes, O(1); listing apps is O(n), n <= `MAX_INSTALLED_APPS` =
  256, and an install is refused when the listing with it, each entry at its
  largest counts and setup, would not fit one frame (`listing_fits`); a sheet is O(p) in the manifest's permissions, p bounded by the
  right enum; a grant change waits for at most one admitted call per
  gate slot and does O(1) writes; a domain block is O(n) over installs.
  The team keeps at most `MAX_APPROVED_VERSIONS` = 256 approvals and
  `MAX_BLOCKED_SOURCES` = 256 blocked domains; one `app_version.*` check is
  O(a + b + d) in the approvals, the blocks and the source's domains, d
  bounded by 127 labels.
- Settings › Plugins (PLUGIN-017) is `src/desktop/settings/model/plugins.ts`,
  pure: the four readings in, the cards, what is still read and what could
  not be read out. Building the listing is O(n log n) in its cards (sorted
  by name), n at most 256 apps plus the servers, agents and helpers listed;
  grouping servers by name is O(s) with one map; search is O(n * q) in the
  query's words. Grouping servers is the MCP servers tab's own `groupsOf`,
  O(s). `ui/plugins-tab.tsx` reads each source through what its owner
  publishes: `InstalledAppsContext.listing`; `useMcpServerList`
  (`ui/use-mcp-servers.ts`, the MCP servers tab's own reducer and requests,
  with `listStanding` in `model/mcp-servers.ts` saying what its list means:
  reading, none, unread with the tab's sentence, or its groups);
  `useNativeHooksChoice` (`ui/native-hooks-rows.tsx`, with its focus and
  visibility re-read); and `useCookieHelpers` (`ui/browser-settings.tsx`,
  which alone decides a helper is ready). Each of those holds its answer with
  the source it came from, so a replaced source reads as being read and its
  late answer changes nothing. `scripts/architecture/stream-owners.mjs` names
  these owners, so a third reader fails the architecture check. Plugins keeps
  nothing between visits and sends no write.
  Not built, for want of a source: the Skills tab, example prompts and
  about text (no manifest field), Try now, team connectors and issue
  providers (no window read), and agent entries. The "Made by Nessa" and
  "From your team" sections are PLUGIN-018.
- An app's page (PLUGIN-022) is `ui/app-settings.tsx` in
  `src/desktop/installed-apps`, drawn by `ui/plugins-tab.tsx` for a card that
  is an installed app. The change that runs and the last refusal are one state,
  held for the window by `useAppChangesOwner` (`ui/use-app-changes-owner.ts`)
  in `InstalledAppsProvider`, so they outlive the page and Plugins itself.
  `useAppChanges` states each change over it and `useAppCatalogue` states Add,
  which keeps no attempt of its own; `changeShown` in the settings model says
  which card or page a change is said on. A change's gateway is wrapped by
  `whileLive` (`adapters/installed-apps-gateway.ts`): once the gateway is replaced its
  answers throw, so no step after one runs. The gateway stays the one
  authority on what is installed and pinned (`InstalledAppsContext`, which
  draws a listing only for the gateway it was read from), the host on which
  apps run and what this computer allows them. Every transition is O(1).
  Not built, for want of a source: how new versions install. It needs a
  gateway answer that a newer shipped or approved version exists, a stored
  choice for each app, and an owner that applies it with no window open.
- An app from its folder (PLUGIN-023): `read_package_folder`
  (`nessa-app-package/src/infrastructure/folder.rs`) reads the manifest and
  then the paths `PackageManifest::declared` lists, O(b) in the bytes read,
  bounded by the package limits; the `installed_app_from_folder` host command
  (`src-tauri/src/app_folder.rs`) gets the dialog and the reader through the
  `AppFolders` port and shares the folder dialog with channels (`choose_folder`,
  `src-tauri/src/channel_paths.rs`). `useAppFolder` states the change over
  the one `run` and hands the package to `setUp` or `update`. It adds no
  state: `app-changes.ts` gains the `folder` and `permission` changes, whose
  names its transitions never read, so its exhaustive test holds for them too.
- The catalogue (PLUGIN-018), before code.
  - `nessa-apps-core`: `shipped` (the compiled list, `ShippedVersion { app,
    digest, name, description }`, and `is_shipped`, O(s) in its s entries),
    `update::trust_of(install, made_by_nessa, install_on_check)`, and
    `catalogue::offered(candidates, installed) -> candidates`, each
    candidate a shipped or approved version with Cedar's trust for it,
    O((s + a) log(s + a) + i log i) with a at most `MAX_APPROVED_VERSIONS`
    and i installs: one sort by app and digest puts each version's copies
    together, a blocked copy first and then a Nessa one, and the first copy
    of each is kept if it is vouched for and its app is not installed, or is
    a shipped version the installed app updates to (PLUGIN-020).
    Trust answers are inputs, so the core decides no policy. The gateway
    sorts what is offered by name then version for the answer.
  - `nessa-app-package`: `infrastructure/shipped.rs` bundles each listed
    package's files with `include_bytes!` and verifies them as any package;
    the Cedar version adapter fills `shipped` from `is_shipped` and asks the
    new action; `team_approved_packages` replaces `team_approved_versions`
    (store version 5), and `team_rules()` reads its keys.
  - Gateway: `plugins.listCatalog` and `plugins.getCatalogPackage` in
    `nessa-installed-apps/src/application.rs` beside `installed` and `read`;
    `plugins.setVersionApproved` gains `package | transfer`; `catalogue_fits`
    beside `listing_fits`. `PluginsListCatalogResult.entries` carries `x-whole`
    at the bound's owner, `MAX_CATALOGUE_ENTRIES` in
    `nessa-installed-apps/src/application.rs`, which a compile-time assertion holds to
    `MAX_APPROVED_VERSIONS` plus `MAX_SHIPPED_VERSIONS`, which another holds
    the shipped list to.
  - Desktop: `src/desktop/settings/model/plugins.ts` gains the `catalogue`
    source (`absent | reading | unread` with its sentence `| read`
    entries), cards keyed `catalogue:<app>:<digest>`, a section per trust,
    `+` on, and Add on the page of, only a card not installed. The reader is one hook,
    `useAppCatalogue` (`src/desktop/installed-apps/ui/use-app-catalogue.ts`),
    over the adapter that already owns `plugins.list`
    (`adapters/installed-apps-gateway.ts`), registered as its own stream in
    `scripts/architecture/stream-owners.mjs`. It reads when Plugins opens and
    again when the installed listing changes. Its state is pure
    (`installed-apps/model/app-catalogue.ts`): a reading is held with the
    gateway it was asked of and the ask it answers, so a replaced gateway
    reads as being read and a late answer changes nothing. Add hands the
    read package to `setUp` in `installed-apps-context.tsx`, the setup sheet
    and install every app takes, naming the gateway it was read from: `setUp`
    and `update` refuse one the window has since replaced, and a sheet still
    open for it closes. One add is one change to an app (PLUGIN-022),
    held by the window: a replaced gateway ends it, so its late answer or
    refusal says and asks nothing and its hung read holds no Add; leaving Plugins
    does not end it, and the setup sheet opens over whatever page is shown. A refusal is
    said by its card or page and dropped once the plugin is installed; when
    the gateway installed it and only this computer's part failed
    (`AppNotPlacedError`), it says that. The sheet is drawn in the layer
    Settings publishes (`showSheetIn`), over Settings while it is open and
    over the window otherwise. Building the sections is O(c log c) in the c
    entries.

  | Fact | Owner | Used, extended or new |
  | --- | --- | --- |
  | Which versions Nessa ships | `nessa_apps_core::shipped` | New |
  | The shipped bytes | `nessa-app-package` `infrastructure/shipped.rs` | New |
  | A version's trust | Cedar `app_version.*` (`CedarAppVersionPolicy`) | Extended (`shipped`, `madeByNessa`) |
  | Reading Cedar's answers as a trust | `nessa_apps_core::update::trust_of` | Moved from the gateway's `trust` |
  | Team approvals and their bytes | `team_approved_packages` in `InstalledAppStore` | Extended (replaces `team_approved_versions`) |
  | How many approvals | `MAX_APPROVED_VERSIONS` | Used |
  | Whether a package can be approved | Cedar `app_version.team_approved` | Extended (needs a source) |
  | Whether a blocked or half-removed app is admitted | Cedar `app_version.*` and `app_endings`, read by `setup::admitted` | Extended |
  | A teardown under way and the outcome it owes | `app_endings` in `InstalledAppStore` | New |
  | What a block request asked, whether it finished, what it ended | `team_source_requests`, `team_block_ended` | New |
  | How many versions Nessa may ship, and their longest words | `nessa_apps_core::shipped` (`MAX_SHIPPED_VERSIONS`) | New |
  | How long a package's version may be | `MAX_PACKAGE_VERSION_BYTES` in `inline.rs` | New: the gateway admits every package handed to it through `admit_inline_package`; one already stored or placed on a computer still opens and uninstalls |
  | One package's size | `MAX_PACKAGE_BYTES` and the 8-file profile | Used |
  | Who may approve | Cedar `plugins.manage` | Used |
  | Who may read the catalogue | Cedar `plugins.manage` | Used |
  | What is installed | `plugins.list` and `InstalledAppStore` | Used |
  | Installing an added version | `plugins.install` with the reviewed digest | Used |
  | The setup sheet | `installed-apps/model/setup-sheet.ts` | Used |
  | The catalogue stream in the window | `use-app-catalogue.ts` over `installed-apps-gateway.ts` | New stream |

  Second owner guards: a copy of the approvals beside
  `team_approved_packages` fails `spec_plugin_018_an_approval_is_one_record`
  (withdraw, then the review is local and the catalogue empty); a trust
  worked out outside Cedar fails the `app_version` mutant check, which
  drops `app_version.made_by_nessa` and expects the shipped row to read
  local; a second reader of `plugins.listCatalog` fails `stream-owners.mjs`; a
  catalogue past one frame fails the `x-whole` check and
  `spec_plugin_018_the_largest_catalogue_fits_one_frame`; a shipped
  package rebuilt without its listed digest fails
  `spec_plugin_018_every_shipped_package_verifies_to_its_listed_digest`.

## Verification

Checks that have landed:

- PLUGIN-001, 002, 005, 006, 008, 011, 013: `AppSetupGrants.tla` (1,378
  states) with eleven caught probes; `nessa-apps-core` Kani proofs
  (`setup_proofs.rs`, `update_proofs.rs`, `generation_proofs.rs`).
- PLUGIN-002: `spec_plugin_002_*` in `crates/nessa-app-package/tests/installed_store.rs`
  and `tests/product/socket/installed_apps/credentials.rs` (turned off on the sheet is
  written with the install row and never issued; turned off later revokes
  and the next credential holds only what is on).
- PLUGIN-004: `setup-sheet.test.ts` (every reachable sheet state, fold past
  five, critical never folded), `app-settings.test.tsx`
  (`sheet-writes-each-owner`, `cancel-keeps-nothing`), and
  `spec_plugin_004_*` in `src-tauri/src/installed_apps.rs` (the computer
  narrows, never widens).
- PLUGIN-014: `spec_plugin_014_*` in `tests/product/socket/installed_apps/credentials.rs`
  (a permission change is requested with before and after, then changed
  with the generation, or recorded failed with whether the store changed).
- PLUGIN-007: `spec_apppane_001_*` in `crates/nessa-app-package/tests/static_package.rs`,
  `[PLUGIN-007|unit|place-accepted]` in `src/desktop/installed-apps/model/setup-sheet.test.ts`.
- PLUGIN-008, 011, 013: `spec_plugin_008/011/013_*` in `installed_store.rs`
  (a step of a replaced install is refused) and `crates/nessa-gateway-work/tests/installed_apps_use_cases.rs`
  (each step is recorded under its install before the store keeps it; a
  step whose record cannot be kept is not kept and the retry finishes; a
  failed project keeps the install at its first step and the retry
  resumes; setup records only the project and live steps).
- PLUGIN-008: `spec_plugin_008_*` in `crates/nessa-gateway-work/tests/unit/app_projects.rs`, through
  the real conversation service and channel store (a retry after the project
  defaults changed finds the same project; a request id used for another
  app's project is refused).
- PLUGIN-011: `spec_plugin_011_*` in
  `crates/nessa-conversation/tests/conversation/channels/app_projects.rs`, through the
  real conversation and channel stores and the checked-in policy (deleting
  an app's project removes its chats, its row and its folder and leaves
  another project's chat; another app's id is refused; a project whose chats
  are not yet erased stays for a retry), and
  `spec_plugin_011_uninstall_removes_the_apps_project_before_it_goes` in
  `crates/nessa-gateway-work/tests/installed_apps_use_cases.rs` (a failed removal keeps the app installed;
  the retry removes the project and records it before the app goes).
- PLUGIN-016: `spec_plugin_016_*` in `tests/conversation/access_policy.rs`
  and `tests/conversation/app_chats.rs` (app-lists-own-project-chats)
  (`app.made_for_act/read/locate` for the app the chat's project was made
  for, and nothing for another app, organization, a plain chat, a deleted
  one, erase, share or move) and in `tests/conversation/channels/app_work.rs` (the
  app starts, sends in and reads a chat in its project; another app can
  neither start one there nor read it; the app reads no chat in another
  project; a chat in the app's project, the app's or the person's, counts
  toward what the app may keep, refuses the app's create past its limit, and
  is left by the app's own delete; after a restart a turn owed a retry in
  such a chat is counted at work and ended by the app's stop).
- PLUGIN-016, 011: eval story `verification/eval/desktop/stories/app-project-chat.ts`
  (an app starts and talks in a chat in its project, the person reads it,
  another app neither reads nor starts one there; uninstall records
  `app_project removed`, the project leaves the person's list and its chat
  is gone). Every eval story stops at gateway start in this container, so
  it runs in CI only.
- PLUGIN-013: `spec_plugin_013_installing_again_with_other_choices_is_not_a_retry`
  in `tests/product/socket/installed_apps/credentials.rs`.
- PLUGIN-014: `spec_plugin_014_work_run_while_unfenced_holds_off_a_fence` in
  `crates/nessa-conversation/tests/conversation/principals.rs` (app issue
  calls run under the app's fence).
- PLUGIN-009: `spec_plugin_009_*` in `tests/conversation/access_policy.rs`
  (`app.channel_use`), and the `app-calls-its-right` rows of the policy
  table at both reaches. An app's `issues.get`, `issues.list` and a
  `issues.create` parent ask Cedar again, with the reach that project is at,
  once the issue's or the list's project is known.
  `spec_plugin_009_an_app_learns_nothing_of_issues_outside_what_it_is_shown`
  in `crates/nessa-gateway-work/src/issues/listing.rs` (a
  list head from the shown issues only),
  `spec_plugin_009_an_app_is_not_told_that_a_task_is_missing` in
  `tests/product/issue_access.rs`, and
  `spec_plugin_009_an_issue_call_naming_another_project_asks_for_it` in
  `tests/product/app_session.rs` (the session's first ask is for everywhere). For an app,
  that Cedar answer is the one reach decision: the project check after it
  only confirms the project is on the person's board (`on_board`), never
  `channel_use` as the app, which allows only its own project.
- PLUGIN-004: `all-gateway-asks-off` in `app-settings.test.tsx` (a
  server app with every gateway ask turned off opens with no credential).
- PLUGIN-003: `app-lead-in-own-project` in the `nessa-auth` policy table
  (`spec_plugin_003_an_app_starts_a_lead_only_in_its_own_project_with_issues_and_chats`:
  allowed with `issues.change` and `sessions.change` in its own project; refused
  without either right, and in another project even with
  `issues.change.everywhere`), and
  `spec_plugin_003_an_issue_asking_for_a_lead_says_so` in
  `tests/product/app_session.rs`, and
  `spec_plugin_003_an_apps_issue_lead_is_the_persons_chat_made_for_the_app`
  in `crates/nessa-conversation/tests/conversation/channels/app_projects.rs`, through the
  real conversation and channel stores and the checked-in policy (the lead,
  created as the app in its project, is the person's, made for the app,
  opened by the person, counted as the app's, left by the app's own delete,
  and removed with the project), and
  `spec_plugin_003_a_governed_apps_issue_lead_starts_before_its_gate_and_not_once_fenced`
  there (with principal admission bound, the lead and its issue land within
  a timeout; once fenced, neither a new lead nor the issue does).
- PLUGIN-003: the `artifacts.create` rows of `app-calls-its-right` in the
  `nessa-auth` policy table (allowed with `artifacts.change` in the app's own
  project; refused everywhere else and with any other right), and
  `spec_plugin_003_a_save_asks_for_the_project_it_names` in
  `tests/product/app_session.rs`.
- PLUGIN-010: `spec_plugin_010_an_app_saves_an_artifact_for_the_person_in_a_chat_made_for_it`
  in `crates/nessa-conversation/tests/conversation/channels/app_artifacts.rs`, through the
  real conversation, channel and attachment stores and the checked-in policy
  (the app's file is held and recorded as version 1 with the person as
  actor and the app as source; the same request is answered with the same
  version; another app, another person, a file past 8 KiB and a chat not
  made for the app are refused; the person's own revision under the app's
  request id is applied, not answered with the app's version);
  `spec_plugin_010_a_save_refused_before_its_chat_says_why_and_leaves_no_chat`
  there (an app at its conversation limit is refused as at its limit, and a
  blank or control-character request id is refused before any chat exists);
  `spec_plugin_010_the_largest_save_fits_one_frame_however_it_is_escaped`
  in `crates/nessa-gateway-work/tests/saved_files.rs`;
  `spec_plugin_010_an_app_writes_a_first_version_for_the_person_without_a_lease`
  in the SDK's artifact tests and the session storage round trip (an app's
  record and a malformed one);
  `spec_plugin_010_an_apps_artifact_reads_as_the_person_with_the_app_beside`
  in `nessa-projection`.
- PLUGIN-003, 010: Save as study sheet in the window and the page.
  `artifacts-gateway.test.ts` (an app's version reads as the person with
  the app beside them) and `artifact-writer.test.ts` (the toolbar names
  "<app> for <person>"); the student workspace's `app/host.test.ts`
  (`artifacts.create` in its own project, nothing before it knows its project)
  and `app/model.test.ts` (the sheet holds the course's open weak spots,
  under a name with no `/`); and the eval story
  `verification/eval/desktop/stories/app-frame-save-study-sheet.ts` (Save as
  study sheet on the mounted page saves one artifact in the app's own
  project, unasked, reading as source app and the person as actor, version
  1, and the Library opens it). It runs in CI only, like every eval story here.
- PLUGIN-010 (`library-filters-by-app`, `library-app-menu-offers-apps-that-exist`):
  `spec_plugin_010_library_filters_by_app` in
  `crates/nessa-conversation/tests/conversation/artifact_library.rs` through
  real Cedar, the listing and the store (the app filter lists only that
  app's artifacts and never reaches a chat the caller cannot read; `apps`
  names every readable app in id order whatever app is asked, narrows with
  every other filter, and only on a first page; `kinds` narrows with the
  app); `spec_plugin_010_library_apps_past_their_bound_are_absent` there
  (64 apps are named, 65 are not, and the kinds are named either way);
  `facets_name_each_kind_and_app_that_exists` in
  `crates/nessa-artifacts/tests/artifacts/library.rs` (the walk and the kinds
  read the app back); the PLUGIN-010 save test in `channels/app_artifacts.rs` (the artifact
  keeps the app beside the person);
  `spec_plugin_010_the_library_names_an_apps_artifact_and_filters_by_app`
  in `crates/nessa-gateway-work/tests/artifacts/library.rs` (the row's
  `app` and `apps` reach the wire, an `app` that is no app id is refused) and
  `spec_plugin_010_a_worst_case_first_page_fits_one_frame` there (a full
  page of rows at every field's bound, with a cursor, every kind and 64
  apps of 64 bytes, fits one frame); `artifacts-gateway.test.ts`,
  `library-ask.test.ts` and `library-feed.test.ts` (the ask, the menu's
  offers, the union once every computer answered, nothing known when one
  said nothing), `library-feed.property.test.ts` (every ordering of asks,
  fetches and answers offers the current question's apps once all
  answered); and the eval story
  `verification/eval/desktop/stories/library-filters-by-app.ts`, where an
  agent's plan is listed beside the sheet the app saved from the window:
  "Any app" lists both, choosing "Student workspace" in the App menu lists
  the sheet alone, and "Any app" again lists both. The setup that saves the
  sheet through the window is shared with `app-frame-save-study-sheet.ts`
  (`saveStudySheetInWindow` in `mounted-app.ts`). The coherence screen `library-app-menu` shoots the
  open menu over the sample's study sheet.
- PLUGIN-010: `spec_plugin_010_*` in
  `crates/nessa-issues/tests/infrastructure/store.rs` through the real SQLite
  store (an app's issue and its opening entry read back as the app and the
  person; a version 8 store keeps its issues and takes an app's; an app is
  stored only beside a person), `spec_plugin_010_an_apps_issue_reads_as_the_app_for_the_person`
  in `crates/nessa-issues-wire/tests/issues.rs`, and `app-actor.test.ts` (the desktop names
  the app and the person).
- PLUGIN-003, 010: eval story `verification/eval/desktop/stories/app-get-help.ts`
  (an app with `issues.change` and `sessions.change` opens an issue with an agent
  lead in its own project without any ask, and the issue names the app and the
  person; the person opens the lead chat, and uninstall removes it; without
  `sessions.change`
  the same call is refused and nothing is written).
- PLUGIN-003, 015: the frame bridge in the window.
  `sandboxed-document-frame.test.tsx` (a call is heard only from the
  mounted frame, only once a document is in it, never after the proxy says
  it left, and JSON-unsafe params name no method);
  `frame-bridge-driver.test.ts` over the real share and a fake app session
  (the call is relayed on the app's session and its answer posted; two
  frames share one credential issue and the session closes with the last;
  a superseded session's calls are answered closed and the next call
  issues again; 1,000 calls while the credential is pending keep
  `pendingLimit`, the rest answered `too_many_requests` at once, and a
  call whose id, method and params would pass `retainedBytesLimit` is refused; a gone
  document is never answered; a gone app is answered
  `app_unavailable`; the gateway's refusal is posted as is; the credential
  is never posted); `host-gateway.test.ts` (the app's session is opened
  with the app's credential alone); `app-relay-api.test.ts`; the student
  workspace's `app/host.test.ts`; and the eval story
  `verification/eval/desktop/stories/app-frame-get-help.ts` (Get help on
  the mounted page opens one issue in the app's own project, with a lead,
  naming the app and the person).

- PLUGIN-006: `spec_plugin_006_team_approves_version` and
  `spec_plugin_006_team_blocks_domain` in
  `crates/nessa-app-package/tests/cedar/app_version_table.rs` (the
  `app_version.*` rows: an approval names one app's bytes; a block covers
  every domain under it, never a text suffix or a parent, never a package
  with no source, and beats an approval), with every mutant caught;
  `spec_plugin_006_*` in `nessa-apps-core`'s `source.rs` (a source is a
  lowercase domain of two labels or more, and lies under each parent);
  `spec_plugin_006_*` in `crates/nessa-gateway-work/tests/installed_apps_use_cases.rs` through the real
  SQLite store and the checked-in policy (an approved version reviews and
  installs as team and its next version stays local; a blocked version is
  refused before anything is recorded and installs again once unblocked;
  a block ends the live app it reaches through the uninstall teardown, each
  record naming the block as its cause, while a failed teardown refuses the
  app's setup and the retry ends it; each app's credentials are revoked
  under its own key, the same on a retry; a failed teardown does not stop
  the sweep, and the failed record names what ended and what failed,
  including an app removed before its last record failed; the registry lists source, version and
  digest; no app installs past what one listing frame holds; approvals past the bound are refused and recorded); and in
  `tests/product/socket/installed_apps/install.rs` and `tests/product/socket/installed_apps/credentials.rs` (`plugins.setVersionApproved` and
  `plugins.setSourceBlocked` are admitted as `plugins.manage` and refused to a
  member; a malformed digest or domain is refused; the wire listing names
  source and digest; an app its failed block has not yet ended is issued no
  credential). `blocked-app-admitted-nothing`:
  `spec_plugin_006_blocked_app_admitted_nothing` in
  `tests/product/socket/installed_apps/admission/core.rs` (a whole app session over a
  socket, with a real credential registry: an app whose block was stored
  but never swept is closed on an open session's next request and at its
  recheck, and refused at sign-in by a gateway started again on the same
  store, its credential still live, and admitted once unblocked; each is
  journalled, the sign-in with `plugin_blocked`). Beside it:
  `spec_plugin_006_a_half_removed_apps_sign_in_is_refused_for_that_reason`,
  `spec_plugin_006_an_app_blocked_between_its_sign_in_and_its_session_is_journaled`
  and `spec_plugin_006_admission_asks_cedar_one_decision_a_request` (one
  `install` at sign-in, one as the session opens, one a call, `issues.list` and
  `issues.get` among them),
  `spec_plugin_006_an_issue_call_policy_cannot_answer_is_not_a_refusal`,
  `spec_plugin_006_another_projects_issue_refused_to_an_app_is_journaled` and
  `spec_plugin_006_an_issue_call_of_an_app_with_no_project_is_journaled`.
  `half-removed-stays-refused` is issued no credential there either
  (`spec_plugin_006_half_removed_stays_refused`). `approval-needs-source`:
  the policy table's row, and `plugin_source_missing` there. In `crates/nessa-gateway-work/tests/installed_apps_use_cases.rs`:
  `spec_plugin_006_half_removed_stays_refused` (a teardown that removed the
  project and not the row, then unblocked: no setup step, admission, update
  or reinstall until uninstalled),
  `spec_plugin_006_a_teardown_that_erased_nothing_leaves_the_app_whole` (a
  revoke that failed marks nothing),
  `spec_plugin_006_retried_block_answered` (a finished block asked again
  after an unblock and a reinstall answers what it ended, records nothing
  and leaves the app; an unfinished one the unblock replaced, and an id
  used for another domain, are refused),
  `spec_plugin_006_a_block_replaced_and_asked_again_is_not_resumed_by_its_first_request`
  (block, unblock, block: the first block stays refused),
  `spec_plugin_006_removal_outcome_kept` (every record after the removal
  refused: the next start records the removal once, with its cause and
  admin) and its row for an install, an uninstall asked again and a block
  asked again, `spec_plugin_006_a_removal_recorded_twice_is_one_record`,
  `spec_plugin_006_an_outcome_that_cannot_be_recorded_holds_up_no_other`
  (a drop refused by the audit; the other drop and an owed removal are still
  recorded, and only the refused one is owed), and
  `spec_plugin_006_approval_needs_source`. The store's own writes are
  `spec_plugin_006_*` in `crates/nessa-app-package/tests/installed_store.rs`,
  with the version 5 upgrade. Eval story
  `verification/eval/desktop/stories/app-team-block.ts` (the registry lists
  the source and digest, the team approves the version, a block ends the
  running app, its session and credential, records the teardown with the
  block as cause, and the app can't be installed again). It runs in CI only.

- PLUGIN-005: `spec_plugin_005_*` in `nessa-apps-core`'s `update.rs`
  (a local app's version and a local version ask; a wider one asks; a
  blocked one is refused); `spec_plugin_005_*` in
  `crates/nessa-gateway-work/tests/installed_apps_use_cases.rs` through the real SQLite store and the
  checked-in policy (`trust-tags`: local, team and blocked reviews, and an
  asked update carries its tag; `blocked-cannot-set-up`: a version whose
  source is blocked is refused, even with the person's yes, before anything
  is recorded; `local-update-asks-again`: a local app's update installs
  nothing and is recorded asked with what is off, still asks once the team
  approves it, a stale digest is refused, and the person's yes revokes,
  fences and stops, keeps install, project, step and the installed trust,
  moves the generation, stores what they left off and is recorded requested, revoked, stopped and
  updated under one operation, and a retry is answered as updated;
  `wider-update-asks-again`: a team version asking the same in another order
  or less installs on its check and keeps what was off, one asking a new
  capability or a new computer ask is recorded asked as widened; an update
  whose chats cannot be stopped is recorded failed and keeps the old bytes,
  one whose request cannot be recorded is not made; an app not live is not
  updated; one the installed list could not hold in a frame is refused
  before anything is recorded or ended); `spec_plugin_005_*` in `tests/product/socket/installed_apps/credentials.rs`
  (the wire: `turnedOff` without a reviewed digest is refused, the asked
  answer names what is off and no app, the person's yes answers the app at
  its new digest, a stale digest is refused, `plugins.update` is admitted as
  `plugins.manage`); `spec_plugin_005_*` in
  `crates/nessa-app-package/tests/installed_store.rs` (an update keeps the
  install id, project, step, place and trust, moves the generation, and
  refuses another install's id; opening a version 5 store turns a team
  install with no source local, leaving a sourced, a Nessa and a local one, and
  keeps each to record through a removal and a later start),
  and in `crates/nessa-gateway-work/tests/installed_apps_use_cases.rs`
  `spec_plugin_005_an_older_stores_team_app_without_a_source_asks_at_its_update`
  (its approved, sourced next version asks),
  `spec_plugin_005_an_older_stores_lowered_trust_is_recorded_once` (an audit
  that refuses keeps it for the next start; recorded again it is one durable
  record, the system's) and
  `spec_plugin_005_lowered_trust_is_recorded_before_the_app_changes` (an
  install, update or uninstall records it first, and is refused when it can't
  be recorded) and
  `spec_plugin_005_an_uninstall_that_cannot_record_lowered_trust_still_stops_the_app`
  (its conversations end and it stays installed) and
  `spec_plugin_005_an_app_is_not_removed_while_its_lowered_trust_is_owed`;
  `setup-sheet.test.ts` (every
  reachable sheet state, an update sheet among them, offers no place;
  trust tags; an update sheet opens with what is off; a blocked update gives
  no answer); `app-settings.test.tsx` (`local-update-asks-again`:
  installing a page as an installed app's id asks the gateway, shows the
  sheet as an update with the trust tag and what is off, Cancel sends
  nothing more, Update sends the reviewed digest and what was left off;
  an update on its check shows no sheet and keeps the computer's grants);
  `settings-view.test.tsx` (an update answered after its window went asks
  nothing and settles);
  and the eval story
  `verification/eval/desktop/stories/app-update-asks-again.ts` (a page made
  into an app is local and asks for no permission: each new version asks
  again, saying so, and installs
  on the person's yes, and the team can't approve one).
  It runs in CI only, like every eval story here.

- PLUGIN-017: `plugins.test.ts` (`check-reachable` over every mix of the
  four sources appearing, failing, being read and going while a card's page
  is open: `EveryReadCardListed`, `PartialSaysSo`, `ShownPageIsListed`, each
  with a negative control; and `lists-every-owner`, `one-name-one-card`,
  `unread-source-said`, `search-narrows`), and `plugins-tab.test.tsx`
  through the owners' contexts (`lists-every-owner`, `unread-source-said`
  with a replaced gateway's late answer ignored, `search-narrows`,
  `opens-its-owner` with the page owning the Settings header,
  `page-follows-the-listing` when the open app is uninstalled and installed
  again, the owner's sentence for a refused list and none for a gateway not
  managing servers, "Nothing installed yet." only once whole, every source
  reading before any answer, no replaced source's card painted in any
  commit, and late hooks and helpers answers ignored). `listStanding` is
  tested in `mcp-servers.test.ts`. No conversation reaches the page
  (gate 19), but its focus is measured in real browsers: the eval stories
  `verification/eval/desktop/stories/settings-plugins-focus.ts` and
  `settings-plugins-focus-webkit.ts` (`focus-follows-the-page`, in Chromium
  and WebKit, through `verification/eval/desktop/plugins-focus.ts` on
  `settings-preview.html?view=plugins`) Tab to a card's open button and
  press Enter, then Shift+Tab to the breadcrumb's Plugins step and press
  Enter, and do the same with the mouse on another card, asserting the
  active element is `#settings-heading` on the page and that card's open
  button after Back. CI's eval workflow runs them (`pnpm eval --tier full
  --engine chromium|webkit`, and the merge tier's stories). The
  coherence screens `settings-plugins` and `settings-plugins-page` shoot
  the list and a card's page.

- PLUGIN-023 (`folder-through-setup-sheet`, `folder-updates-installed`,
  `folder-refusal-said`, `folder-unfinished-said`,
  `replaced-gateway-changes-nothing`):
  `src-tauri/src/app_folder.rs` (cancelled, dialog failed, refused, read, on a
  stand-in port); `crates/nessa-app-package/tests/package_folder.rs` (whole folders byte for
  byte, a link out of the folder, each refusal); `plugins-tab.test.tsx`; and
  the eval story `verification/eval/desktop/stories/app-from-folder.ts`.
- PLUGIN-017 (`server-names-its-workspace`): `plugins.test.ts` and
  `plugins-tab.test.tsx`; the coherence screen `settings-plugins-workspace`
  shoots the cards and the open Add menu with two workspaces.
- PLUGIN-022: `app-changes.test.ts` (`one-change-at-a-time`,
  `refusal-names-its-app`); `app-settings.test.tsx` through the real
  `InstalledAppsProvider` with the host mocked (open, stop, pin, grants,
  uninstall and its question, an unfinished setup, a refusal);
  `plugins-tab.test.tsx` (`app-page-settles-it`, `one-change-at-a-time` across
  leaving Plugins and through an add, `replaced-gateway-changes-nothing`,
  `uninstall-asks-first` with
  focus after the page went, `refusal-names-its-app` on the card and under
  the list, `no-new-app-form`); and the eval stories
  `verification/eval/desktop/stories/app-open-stop-uninstall.ts` and
  `app-settings-grants.ts`. The coherence screens `settings-plugins-app`,
  `settings-plugins-app-unfinished` and `settings-plugins-uninstall` shoot the
  page, an unfinished setup and the question.

- PLUGIN-018 (`shipped-is-made-by-nessa`, `shipped-never-blocked`): the
  three Kani proofs under Model rules (`cargo kani` in
  `crates/nessa-apps-core`); `spec_plugin_018_*` in `nessa-apps-core`'s
  `shipped.rs`, `update.rs` and `catalogue.rs`; the `app_version.*` table
  rows `shipped-is-made-by-nessa`, `shipped-names-the-bytes`,
  `shipped-names-the-app`, `approval-is-not-made-by-nessa` and
  `shipped-never-blocked` (a block on a shipped version's source forbids
  all three actions) with every mutant caught;
  `spec_plugin_018_every_shipped_package_verifies_to_its_listed_digest` and
  `spec_plugin_018_a_shipped_version_at_another_digest_is_refused` in
  `crates/nessa-app-package/tests/shipped.rs`; and
  `spec_plugin_018_shipped_is_made_by_nessa` in
  `tests/product/socket/installed_apps/catalogue.rs` (the catalogue lists Student
  workspace as Nessa's with its name and description, and
  `plugins.getCatalogPackage` answers its bytes by transfer, reviewed as Nessa).
- PLUGIN-018 (`approval-keeps-bytes`, `approval-digest-mismatch-keeps-nothing`,
  `withdrawal-drops-bytes`): `spec_plugin_018_*` in
  `crates/nessa-app-package/tests/installed_store.rs` (an approval keeps
  its bytes as one record; withdrawal removes them; past
  `MAX_APPROVED_VERSIONS` is refused; changed approved bytes are refused on
  load; a version 4 store's approvals are dropped and kept to record) and
  in `tests/product/socket/installed_apps/catalogue.rs` (approve with `package` and
  with `transfer`; bytes of another digest or app are `plugin_review_stale`
  and nothing is kept or recorded; approving without bytes, withdrawing
  with them, or naming both is `invalid_request`; a withdrawal leaves the
  review local and the catalogue without it); still `plugins.manage` only
  (`spec_plugin_006_*` there); `spec_plugin_006_approvals_past_the_bound_are_refused_and_recorded`
  in `crates/nessa-gateway-work/tests/installed_apps_use_cases.rs` with real packages;
  `spec_plugin_018_approvals_an_older_store_held_are_recorded_dropped`
  there (an audit that refuses keeps them for the next start),
  `spec_plugin_018_approving_a_dropped_version_again_records_the_drop_first`
  (nothing says dropped after the approval),
  `spec_plugin_018_a_drop_recorded_twice_is_one_record`,
  `spec_plugin_018_two_drops_of_one_version_are_two_records` and
  `spec_plugin_018_a_dropped_approval_is_recorded_as_the_systems` (the
  durable record's cause and initiator).
- PLUGIN-018 (`catalogue-leaves-out-installed`, `catalogue-fits-one-frame`,
  `catalogue-read-listed-only`): `spec_plugin_018_*` in
  `tests/product/socket/installed_apps/catalogue.rs` (admitted as
  `plugins.manage`, refused to a session without it; Nessa and team
  entries by name then version; an installed app at any version left out
  and back after uninstall; a blocked approval left out;
  `spec_plugin_018_the_largest_catalogue_fits_one_frame`: approvals of a
  64-byte app id, 128-byte versions and every right until one is
  refused `plugin_rule_limit_reached`, recorded failed, after which the
  catalogue's answer is within one frame with room for every version Nessa
  may ship, whose longest words match the protocol's; `plugins.getCatalogPackage` answers a
  listed entry inline and by transfer, and `plugin_not_installed` otherwise)
  and `spec_plugin_018_shipped_words_fit_the_catalogue_entry` in
  `nessa-apps-core` (every shipped name and description within its bound);
  and in `crates/nessa-gateway-work/tests/installed_apps_use_cases.rs` through the real store and policy
  (`spec_plugin_018_approvals_leave_room_for_every_version_nessa_may_ship`,
  and each ordering row above: `spec_plugin_018_add_installs_under_the_trust_the_sheet_showed`,
  `..._an_approval_withdrawn_before_add_installs_as_local`,
  `..._a_source_blocked_before_add_installs_nothing`,
  `..._an_app_another_window_added_is_not_added_again`).

- PLUGIN-020 (`shipped-version-offered`, `only-nessa-made-is-offered`,
  `updates-in-place`): the `catalogue_proofs.rs` proof above;
  `spec_plugin_020_only_a_live_app_nessa_made_is_offered_the_version_nessa_ships`
  in `nessa-apps-core` (each reason alone leaves the app out);
  `spec_plugin_020_an_app_nessa_made_is_offered_the_shipped_version_and_updates_in_place`
  in `crates/nessa-gateway-work/tests/installed_apps_use_cases.rs` through the real store and policy (offered
  only while another version is held, installed without asking, with the
  install, project, place, trust and turned-off permissions kept). Records across an update are
  `spec_plugrec_005_kept_over_update`.
- PLUGIN-021: `one-app-every-sign-in` is
  `the_owners_desktop_window_issues_and_no_other_surface_does` in
  `crates/nessa-auth-adapters/src/local/registry/app_credentials.rs` (issued
  from the window or from the owner's own sign-in, it is the same app acting
  for the same person) and the eval story
  `verification/eval/desktop/stories/app-every-sign-in.ts` (installed from the
  owner's own sign-in, it saves a sheet from the window, the Library shows it,
  and uninstalling from the first sign-in removes the project);
  `one-project-every-sign-in` and `any-sign-in-uninstalls` are
  `spec_plugin_021_*` in `crates/nessa-gateway-work/tests/unit/app_projects.rs`,
  with who asked read from the apps audit by the story, and who the app acts for in
  `spec_plugin_021_an_app_acts_for_the_window_once_the_gateway_has_one`
  (nessa-server).
- PLUGIN-020 (`update-pressed-not-automatic`, `update-refusal-said`, and
  `only-nessa-made-is-offered` on the desktop): `plugins.test.ts` (which
  installed app carries an update, its words, and an attempt drawn on the
  app's card); `plugins-tab.test.tsx` through the real
  `InstalledAppsProvider` (nothing is sent before Update; the version read is
  the one sent; the button goes and focus stays on the page; a refusal is
  said there; no button where apps cannot be installed); and the eval story
  `verification/eval/desktop/stories/plugins-shipped-update.ts`.
- PLUGIN-018 (`catalogue-unread-said`, `add-through-setup-sheet`, the
  desktop): `answer-rules.test.ts` (another app or version refused); `plugins.test.ts` (`InstalledNeverOffered`,
  `EveryOfferedVersionListedOnce` and `ReplacedCatalogueDrawsNothing` over
  every reachable state, each with a negative control; sections split by
  trust; what a version asks for in the setup sheet's words; who vouched for
  an installed app); `plugins-tab.test.tsx` through the real
  `InstalledAppsProvider` (a refused or unanswered catalogue says so in its
  sentence; a replaced gateway's late answer draws nothing; Add opens the
  setup sheet with the trust tag, Cancel sends nothing and gives focus back;
  the reviewed bytes and digest are installed and its page and, on Back, its card take the focus;
  the page becomes the installed app's; a version no longer offered is said;
  no sheet for a version read from a replaced gateway; a read a replaced
  gateway refused, or never answers, says nothing and holds no Add on the new
  one; nothing is installed on a gateway the package was not read from; an
  add under way and a refused one are said by its page, or its card after Back; a
  plugin another window installed first is not refused; one this computer
  could not finish is said to be installed; no Add where apps cannot
  be installed); `settings-view.test.tsx` (`sheet-every-step`: the setup and
  the update sheet are drawn in Settings' layer while it is open and in the
  window's otherwise, and stay answerable as it opens and closes); `stream-owners.test.mjs` (a second reader is refused); and
  the eval story `verification/eval/desktop/stories/plugins-catalogue-add.ts`
  (in the window: open Student workspace under Made by Nessa, Add, Cancel,
  Add again, the setup sheet says "Made by Nessa", set up, and it is under
  Installed only; then + on a team version under From your team the same way,
  with the focused element checked at each step, and every setup sheet, here
  and in `app-setup-sheet.ts`, checked to be painted
  over Settings with the page behind it made hit-testable, which visibility
  and a click do not show). The coherence screens
  `settings-plugins-catalogue`, `settings-plugins-catalogue-page` and
  `settings-plugins-setup-sheet` shoot the three sections, the page with Add
  and the sheet over them.
- PLUGIN-019: `spec_plugin_019_*` in `tests/product/socket/installed_apps/credentials.rs`
  (`plugins.getPermissions` answers what was asked for, in the review's order, and
  which are off, before and after a change; a permission the package does
  not ask for is refused with nothing recorded and no sign-in ended);
  `app-permissions.test.ts` (the newest answer of the current gateway; one
  change at a time; a refused change keeps the last answer until the next);
  `app-session-share.test.ts` (an app whose permissions are all off is not
  gone, so an open page signs in again once one is on; one that asks for
  nothing is refused the same way and holds nothing);
  `open-standalone-app.test.ts` (two sign-ins asked for at once are issued
  and kept in turn, so the newest is kept; a restart that failed is reported and
  done on the retry);
  `plugins-tab.test.tsx` (one switch each, critical ones on their own cards;
  the switch waits for the answer with focus kept; refused, unread and
  asked-for-nothing say so); and the eval story
  `verification/eval/desktop/stories/plugin-permission-switch.ts` (turned
  off in Settings, a page already open sends nothing more; on again, it
  sends).

A chat keeps its project's `madeFor` from the moment it is made (the
project's is fixed for its life), so every conversation check reads it from
the chat alone; Cedar's `app.made_for_act`, `app.made_for_read` and
`app.made_for_locate` let only that app act on it, never erase, share or
move it. Uninstall, after fencing and erasing the app's own work, deletes
the project as the person (`delete_app_project`): every chat in it, then
the project row, its places, coordinator replacements and reply styles, in
one write that refuses while a chat is still placed there. A chat whose
erasure is not finished keeps the project, and the uninstall fails so a
retry finishes it. The folder Nessa made for the project goes only when it
is empty: files an agent left there are the person's. The record of past
owner moves (`channel_transfers`) is kept, as it is never changed. Trust is decided in one
place, Cedar's `app_version.*` policies (`CedarAppVersionPolicy` in
`nessa-app-package`), asked by the gateway's installed apps: blocked when
`install` is denied, team when `installOnCheck` is allowed, local
otherwise; made by Nessa when `madeByNessa` is allowed over the shipped
list, all three read by `nessa_apps_core::update::trust_of`. An install keeps the
trust it was decided under, and a later approval does not change it. The
store's refusal of a blocked trust stays a guard: a blocked version is
refused before the store is asked. An install of the same bytes is a retry
only when it makes the same choices the install stored (`chosen_off`,
`chosen_sidebar`, kept apart from later permission and sidebar changes);
with other choices it is refused as already installed. Setup runs under the
install lock; each step is kept only for the install id that started it and
its audit record (`app-<install id>-setup_<step>`) is written first, so a
record that cannot be kept stops the step. Until setup is live the app gets
no credential and no sidebar place; an install whose project could not be
made (for example the owner's project limit) stays at its first step, is
answered with the refusal, and a retry or an uninstall settles it. A
permission change revokes the app's credentials and ends its work before it
stores the new set, so a failed revoke changes nothing. The store's version 3 schema is not migrated from older
stores (alpha: stores reset). An app's `issues.create` asking for an agent
lead (`startLead`) without `sessions.change` left on, or outside its own project, is
refused by `app_call.shape` before anything is written.
