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
sourceRevision: "4f7c6ba28dd4a721d2609e1b345db28072b3f9ed"
sources:
  - design/features/gateway/plugins.md
  - crates/nessa-gateway/src/installed_apps/application.rs
  - crates/nessa-conversation/src/application/service/principals.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/AppSetupGrants.tla
  config: tla/services/gateway/AppSetupGrants.cfg
modelCheck:
  sourceRevision: "4f7c6ba28dd4a721d2609e1b345db28072b3f9ed"
  checker: tlc-1.7.4
  date: 2026-12-20T18:06:35.863Z
  config: tla/services/gateway/AppSetupGrants.cfg
  modelDigest: 99c9793fc2ed4da27644d4ff2af4c389c968b79c56ebc1e13981f4ca3660e56a
  states: 1378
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
install row, the app's project channel, the person's first conversation in
it, then live. Calls go through the app's gate, described on
[the gate's page](app-principal-gate.md); uninstall ends the app as
[the teardown page](app-principal-teardown.md) describes.

```mermaid
stateDiagram-v2
    [*] --> Row: person approves the setup sheet
    Row --> Project: project made (id from the install)
    Project --> Own: first conversation made as the owner (id from the install)
    Own --> Live: setup finished
    Project --> Project: crash / resume finds the same project
    Own --> Own: crash / resume finds the same conversation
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
  and finishes. The project and the conversation have ids derived from the
  install, so a step done twice finds what the first made, the app is never
  shown half made, and a reinstall gets new ones. Setup holds the install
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
  any other version, and every local app's, asks the person.
- **Team block.** Blocking the app's source ends it the same way as
  uninstall.

## Bounded rule model

One app, one call slot, two digests, the generation bounded at 1, the trust
chosen at the start, the gate abstracted to one holder and the end to one
step. It checks that nothing runs before setup is live, that only approved
bytes run, that an admitted call holds the generation in force, that a
retried setup makes one project and one conversation, that a live app has
both, that a local app's or
a wider update was approved by the person, that uninstall and block leave
nothing, and, under weak fairness of setup steps, that setup finishes. It
does not check the Rust code or Cedar's policies.
