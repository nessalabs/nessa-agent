---
id: gateway-app-setup-grants
title: Set an installed app up once, change what it may do, review its updates
kind: statechart
status: proposed
parent: gateway
summary: Setup is a saga of recorded steps that never shows an app half made; a
  permission change or an approved update bumps the install generation under the
  app's gate; a new version waits for review, and a local app's always asks the
  person.
sourceRevision: "d9a2982c620193d7ae527a735758b1772c49d1c5"
sources:
  - design/features/gateway/plugins.md
  - crates/nessa-installed-apps/src/application.rs
  - crates/nessa-gateway-work/src/installed_apps/installs.rs
  - crates/nessa-apps-core/src/update.rs
  - crates/nessa-apps-core/src/setup.rs
  - crates/nessa-apps-core/src/source_request.rs
  - crates/nessa-conversation/src/application/service/sharing/principals.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/AppSetupGrants.tla
  config: tla/services/gateway/AppSetupGrants.cfg
modelCheck:
  sourceRevision: "4f7c6ba28dd4a721d2609e1b345db28072b3f9ed"
  checker: tlc-1.7.4
  date: 2026-12-20T20:35:46.489Z
  config: tla/services/gateway/AppSetupGrants.cfg
  modelDigest: e14eda501c7c3e4c49efb79bcf1be57e115e70b465233d1e2d58ed64802407bc
  states: 1364
  held:
    - TypeOK
    - SetupNeverHalfMade
    - ApprovedBytesOnly
    - AdmittedUnderCurrentGrant
    - OneProject
    - LiveHasItsPlace
    - LocalUpdateAskedPerson
    - NoSilentWidening
    - UninstallLeavesNothing
    - BlockedLeavesNothing
    - SetupFinishes
  broke: []
  unchecked: []
---
# Set an installed app up once, change what it may do, review its updates

The person approves one setup sheet. Setup then runs as recorded steps: the
install row, the app's project channel, then live. No conversation is made
at setup: the first chat starts when the person opens the app. Calls go
through the app's gate, described on
[the gate's page](app-principal-gate.md); uninstall ends the app as
[the teardown page](app-principal-teardown.md) describes.

```mermaid
stateDiagram-v2
    [*] --> Row: person approves the setup sheet
    Row --> Project: project made (id from the install)
    Project --> Live: setup finished
    Project --> Project: crash / resume finds the same project
    Live --> Loaded: bytes on disk match the approved digest
    Loaded --> Loaded: call sent / admitted only with a current credential
    Loaded --> Loaded: permission changed / credential revoked, chats fenced and stopped, generation + 1
    Loaded --> UpdateWaiting: new version arrives
    UpdateWaiting --> Live: approved (person, or Nessa/team check with no new permission) / generation + 1, reload
    UpdateWaiting --> Loaded: declined / old bytes keep running
    Loaded --> [*]: uninstall or team block (teardown)
    Live --> [*]: uninstall or team block (teardown)
    Project --> [*]: uninstall or team block (teardown)
    Row --> [*]: uninstall or team block (teardown)
```

## Why each step is there

- **Recorded steps.** A setup cut short resumes from its last recorded step
  and finishes. The project has an id derived from the install, so a step
  done twice finds what the first made, the app is never
  shown half made, and a reinstall gets a new one. Setup holds the install
  lock, a step is kept only for the install that started it, and its audit
  record is written before the store keeps it. The app gets a credential
  and a sidebar place only once setup is live. A gateway that runs no
  conversations has no project step, so its install row is already live:
  it admits the app and reports the step as `live`.
- **Load check.** The page loads only when the bytes kept for it have the
  approved digest; swapped files are refused.
- **The generation.** A credential is issued at the generation in force,
  holding what the person has on, and any it held before is revoked. A
  permission change or an approved update first revokes the credential, then
  fences the app's chats under the gate, so a call admitted before it has
  landed, and stops them; only then does the store write the change and move
  the generation. So a call under an older generation has no live
  credential. Nothing is issued in the same step: the next credential asked
  for is issued at the new generation and lifts the fence.
- **Update review.** A new version waits on the setup sheet in the window
  and the old bytes keep running; the gateway keeps nothing of it.
  A version made by Nessa or approved by the person's team installs once
  its check passes and only if it asks for no new permission;
  any other version, and every local app's, asks the person. The app keeps
  the trust it was installed under, so a local app's version asks even when
  the team approved it. A new permission is anything, in Nessa or on this
  computer, the installed version did not ask for
  (`nessa_apps_core::update::widens`), and `update::decide` makes the call
  from both trusts and that answer, the trusts coming from Cedar's
  `app_version.*`. The check is that the package verifies to the digest
  Nessa ships or the team approved; there is no publisher signature apart
  from it. A blocked version is refused, a yes to another digest than the
  one sent is refused as a stale review, and the bytes already installed are
  answered as updated with nothing changed.
  An update that asks is recorded asked and changes
  nothing; the desktop shows the setup sheet again, opened with what the
  person has off. An update that installs, on its check or on the person's
  yes, revokes the credential and fences and stops the app's chats under
  the change lock, then writes the new bytes and what is off in one store
  write that keeps the install, its project and its step and moves the
  generation; a failed revoke or write is recorded and keeps the old bytes.
- **Who vouches.** Cedar's `app_version.*` policies say who vouches for a
  version. Nessa does for an app id and digest on its compiled list
  (`nessa_apps_core::shipped`). The team does for the versions an
  organization admin approved by app and digest, sending the bytes, which
  are kept with the approval so both kinds can be added from Settings. An
  approval is refused when the catalogue of them would not fit one frame,
  with room kept for the versions a later Nessa may ship. Approvals from a
  store that kept no bytes are dropped when it is opened; each drop is
  its own record, even when a later upgrade drops the same version again,
  at the start of the gateway or before the same version is
  approved or withdrawn again. A package whose manifest names no source is a
  local app: it can't be approved, and `app_version.team_approved` never
  vouches for one. One an older store kept as the team's becomes local when
  that store is opened, so its next version asks. That change is recorded as
  the system's at the gateway's start, or before the app is installed, updated
  or uninstalled.
- **Team block.** An organization admin blocks a source domain, which beats
  an approval. A blocked version is neither installed, updated to, set up
  further nor given a credential, and an app's session asks the same policy
  when it signs in, on each request and at its recheck. So the block takes
  effect when it is stored, even if the gateway stops before the teardown. Blocking a source ends each installed app
  under it, set up or not, the same way as uninstall, and each
  teardown record names the blocked source as its cause. Each app's
  credentials are revoked under a key derived from the block's request id
  and the app, so a retry of the block answers from the same receipt. A
  failed teardown does not stop the others; the failed block's record names
  the apps it ended and the apps that failed, and a retry finishes them. A
  finished request asked again is answered from what was kept with the
  block and changes nothing; an unfinished one is refused once another
  change has replaced its rule (`nessa_apps_core::source_request`).
- **Half removed.** A teardown is marked in `app_endings` once the
  credentials are revoked and before anything is erased. Until the row goes,
  the app is refused setup, updates, credentials and sessions
  (`nessa_apps_core::setup::admitted`), block or no block; uninstalling it
  again finishes. The write that removes the row turns the mark into the
  outcome still owed to the audit, recorded at once, or at the next start
  when that failed.

## Bounded rule model

One app, one call slot, two digests, the generation bounded at 1, the trust
chosen at the start, the gate abstracted to one holder and the end to one
step, so the time between storing a block and its teardown, a half-removed
app and a repeated block request are not in it: the Kani proofs and tests
under PLUGIN-006 hold those. It checks that nothing runs before setup is live, that only approved
bytes run, that an admitted call holds the generation in force, that a
retried setup makes one project, that a live app has it, that a local
app's or a wider update was approved by the person, that uninstall and block leave
nothing, and, under weak fairness of setup steps, that setup finishes. It
does not check the Rust code or Cedar's policies. Its one step for a
permission change or an approved update stands for revoking the credential,
fencing, the store write and the next credential issued.
