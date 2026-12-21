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
sourceRevision: "1c37a99bc0ac9a3f794029d59cf76b21af0ec71c"
sources:
  - design/features/gateway/plugins.md
  - crates/nessa-gateway/src/installed_apps/application.rs
  - crates/nessa-apps-core/src/update.rs
  - crates/nessa-conversation/src/application/service/principals.rs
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
at setup: the first chat starts when the person opens the app. Calls go through the app's gate, described on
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
    Loaded --> Loaded: permission changed / gate taken, credential revoked and reissued, generation + 1
    Loaded --> UpdateWaiting: new version arrives
    UpdateWaiting --> Live: approved (person, or Nessa/team check with no new permission) / generation + 1, reload
    UpdateWaiting --> Loaded: declined / old bytes keep running
    Loaded --> [*]: uninstall or team block (teardown)
    Row --> [*]: team block
```

## Why each step is there

- **Recorded steps.** A setup cut short resumes from its last recorded step
  and finishes. The project has an id derived from the install, so a step
  done twice finds what the first made, the app is never
  shown half made, and a reinstall gets a new one. Setup holds the install
  lock, a step is kept only for the install that started it, and its audit
  record is written before the store keeps it. The app gets a credential
  and a sidebar place only once setup is live.
- **Load check.** The page loads only when the bytes on disk have the
  approved digest; swapped files are refused.
- **The generation.** A call carries the generation of the credential it
  was sent with and is admitted only if that is the current one. A
  permission change or an approved update takes the gate first, so a call
  admitted before it lands before the generation moves, then the credential
  is reissued.
- **Update review.** A new version waits and the old bytes keep running.
  A version made by Nessa or approved by the person's team installs once
  its signature check passes and only if it asks for no new permission;
  any other version, and every local app's, asks the person. The app keeps
  the trust it was installed under, so a local app's version asks even when
  the team approved it. A new permission is anything, in Nessa or on this
  computer, the installed version did not ask for
  (`nessa_apps_core::update::widens`), and `update::decide` makes the call
  from both trusts and that answer, the trusts coming from Cedar's
  `app_version.*`. An update that asks is recorded asked and changes
  nothing; the desktop shows the setup sheet again, opened with what the
  person has off. An update that installs, on its check or on the person's
  yes, revokes the credential and fences and stops the app's chats under
  the change lock, then writes the new bytes and what is off in one store
  write that keeps the install, its project and its step and moves the
  generation; a failed revoke or write is recorded and keeps the old bytes.
- **Team block.** An organization admin approves a version by app and
  digest, sending its bytes, which are kept with the approval so the team's
  plugins can be added from Settings, and blocks a source domain; Cedar's `app_version.*` policies decide
  both. A blocked version neither installs nor gets a credential. Blocking a
  source ends each live app under it the same way as uninstall, and each
  teardown record names the blocked source as its cause. Each app's
  credentials are revoked under a key derived from the block's request id
  and the app, so a retry of the block answers from the same receipt. A
  failed teardown does not stop the others; the failed block's record names
  the apps it ended and the apps that failed, and a retry finishes them.

## Bounded rule model

One app, one call slot, two digests, the generation bounded at 1, the trust
chosen at the start, the gate abstracted to one holder and the end to one
step. It checks that nothing runs before setup is live, that only approved
bytes run, that an admitted call holds the generation in force, that a
retried setup makes one project, that a live app has it, that a local
app's or
a wider update was approved by the person, that uninstall and block leave
nothing, and, under weak fairness of setup steps, that setup finishes. It
does not check the Rust code or Cedar's policies.
