---
id: gateway-app-project-chats
title: Chats an installed app starts in its own project
kind: statechart
status: proposed
parent: gateway
summary: The person owns every chat in an app's project; the app acts on a chat
  only because its project was made for this install; uninstall removes the
  project and its chats, so a reinstall starts clean.
sourceRevision: "375348dc6b5774035103b7a414dbd6b51b70f031"
sources:
  - design/features/gateway/plugins.md
  - design/features/gateway/plugin-records.md
  - crates/nessa-conversation-stores/src/infrastructure/access_policy/cedar/ownership.cedar
  - crates/nessa-installed-apps/src/application.rs
  - crates/nessa-conversation/src/application/service/sharing/principals.rs
  - crates/nessa-gateway-work/src/issues/listing.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/AppProjectChats.tla
  config: tla/services/gateway/AppProjectChats.cfg
modelCheck:
  sourceRevision: "ea3b78ffb819a8bd035f1dd0f50b464874040a8a"
  checker: tlc-1.7.4
  date: 2026-12-21T05:54:58.383Z
  config: tla/services/gateway/AppProjectChats.cfg
  modelDigest: 8c73c3023ee838ac0a2c4aec6c19527ac31b3f9184e1d0740588a1768b90ce67
  states: 10
  held:
    - TypeOK
    - AppActsOnlyInItsProject
    - NoOrphanChats
    - UninstallLeavesNoChats
    - OtherProjectsKept
    - RetiredNeverLive
  broke: []
  unchecked: []
---
# Chats an installed app starts in its own project

Setup makes one project for the install, described on
[the setup page](app-setup-grants.md). The app starts chats there. The
person owns those chats, so they show in the person's project like any
other; the app may act on one only because the chat's project was made for
this install (the chat's `madeFor`, copied from its project when it is
created). Uninstall removes the project and
its chats under the app's gate; a reinstall is a new install with a new
project.

```mermaid
stateDiagram-v2
    [*] --> Live: setup made the project for this install
    Live --> Live: app starts a chat in its project (person owns it)
    Live --> Acting: app acts on a chat whose project was made for it
    Acting --> Live: act lands, gate let go
    Live --> Gone: uninstall under the gate / project and its chats removed
    Gone --> Live: reinstall / new install, new project (the old one stays retired)
```

## Why each step is there

- **One owners.** The person owns the chat, so it is listed, moved and
  deleted like the rest of the project. The app's reach is a separate
  permit keyed on the project's `madeFor`, never ownership.
- **The issue lead is one of them.** An agent lead the app starts with an
  issue (`startLead`, PLUGIN-003) is created the same way, as the app in
  its project, so it is the person's chat made for the app: counted as the
  app's work and removed with the project. When the issue is refused after
  the lead started, the lead stays, since the app's own delete leaves it.
- **So is a saved artifact's chat.** `artifacts.create` (PLUGIN-003, 010)
  starts its chat the same way and records the file there for the person,
  with the app beside them. A save whose name, type or size is refused
  starts no chat. The chat's id comes from the app and the save's
  `requestId`, so a retry finds the chat and the record its first attempt
  made instead of saving twice; if the record is refused, the chat stays, as
  a refused issue's lead does.
- **Its agents may write the app's records.** A chat's `madeFor` also says
  whose records its agent reaches (`list_records`, `read_record`,
  `write_record`, [plugin records](../../../../design/features/gateway/plugin-records.md)),
  while the app holds `records.change` (`records.read` for the reads). Each record names the chat that wrote it.
  Uninstall removes the records with the package, after the project and its
  chats are gone.
- **Chat first, then the gate.** A save's chat and an issue's lead are each
  created as the app's own admitted create, under its gate, and the record
  or the issue is written afterwards in `while_unfenced`
  (`create_then_while_unfenced`); neither call holds the gate its chat's
  create waits for, and nothing is recorded or filed once uninstall has
  fenced the app. A lead created just before the fence is the person's chat
  made for the app and goes with the project.
- **Under the gate.** Uninstall waits for an act in flight to land, then
  removes the project and its chats, so nothing the app started is left
  behind and no act lands after.
- **New install, new projects.** Uninstall retires the install, so setup
  can never make it live again. A reinstall cannot reach the old
  install's chats: they went with the old project.
- **Counted as the app's work.** Every chat in the project, the app's or
  the person's, counts toward what the app may keep and run, read from the
  chats' `madeFor` under [the app's gate](app-principal-gate.md), and the
  app's stop ends its work there, across a restart too. The app's own
  delete leaves them: they are the person's, and go with the project.
- **Only the app's projects.** Uninstall removes nothing outside the
  project made for the install, and the app cannot act on a chat in any
  other project of the person's, even while that chat exists. The exception
  is a permission the person turns on, `sessions.read.everywhere` or
  `sessions.change.everywhere`
  ([full chat access](../../../../design/features/gateway/plugin-chat-access.md)):
  it is a separate permit read from the app's live credential, and a chat
  reached only that way is not the app's work. Uninstall leaves it, and the
  app's stop does not end it.

## Bounded rule model

Two installs, one chat a project, one chat in another project of the
person's that outlives every install, the gate abstracted to the one chat
being acted on. It checks that the app acts only on a chat in the project
made for its live install, that no chat outlives its install, that
uninstall leaves the project with no chat and every other project as it
was, and that an uninstalled install is never live again. It does not check the Rust code or
Cedar's policies.
