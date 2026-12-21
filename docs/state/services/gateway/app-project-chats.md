---
id: gateway-app-project-chats
title: Chats an installed app starts in its own project
kind: statechart
status: proposed
parent: gateway
summary: The person owns every chat in an app's project; the app acts on a chat
  only because its project was made for this install; uninstall removes the
  project and its chats, so a reinstall starts clean.
sourceRevision: "ea3b78ffb819a8bd035f1dd0f50b464874040a8a"
sources:
  - design/features/gateway/plugins.md
  - crates/nessa-conversation/src/infrastructure/access_policy/cedar/ownership.cedar
  - crates/nessa-gateway/src/installed_apps/application.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/AppProjectChats.tla
  config: tla/services/gateway/AppProjectChats.cfg
modelCheck:
  sourceRevision: "ea3b78ffb819a8bd035f1dd0f50b464874040a8a"
  checker: tlc-1.7.4
  date: 2026-12-21T04:46:51.937Z
  config: tla/services/gateway/AppProjectChats.cfg
  modelDigest: d2f82166c40b0a1f16f1bf0b9c2a36e9be9ecd8097ce46eda21f12839586cb9b
  states: 8
  held:
    - TypeOK
    - AppActsOnlyInItsProject
    - NoOrphanChats
    - UninstallLeavesNoChats
  broke: []
  unchecked: []
---
# Chats an installed app starts in its own project

Setup makes one project for the install, described on
[the setup page](app-setup-grants.md). The app starts chats there. The
person owns those chats, so they show in the person's project like any
other; the app may act on one only because the chat's project was made for
this install (the channel's `madeFor`). Uninstall removes the project and
its chats under the app's gate; a reinstall is a new install with a new
project.

```mermaid
stateDiagram-v2
    [*] --> Live: setup made the project for this install
    Live --> Live: app starts a chat in its project (person owns it)
    Live --> Acting: app acts on a chat whose project was made for it
    Acting --> Live: act lands, gate let go
    Live --> Gone: uninstall under the gate / project and its chats removed
    Gone --> Live: reinstall / new install, new project
```

## Why each step is there

- **One owner.** The person owns the chat, so it is listed, moved and
  deleted like the rest of the project. The app's reach is a separate
  permit keyed on the project's `madeFor`, never ownership.
- **Under the gate.** Uninstall waits for an act in flight to land, then
  removes the project and its chats, so nothing the app started is left
  behind and no act lands after.
- **New install, new project.** A reinstall cannot reach the old install's
  chats: they went with the old project.

## Bounded rule model

Two installs, one chat a project, the gate abstracted to the one chat being
acted on. It checks that the app acts only on a chat in the project made
for its live install, that no chat outlives its install, and that uninstall
leaves the project with no chat. It does not check the Rust code or
Cedar's policies.
