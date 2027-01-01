---
id: gateway-definitions
title: Versions of a saved agent or skill
kind: statechart
status: implemented
parent: gateway
summary: A saved agent or skill gets versions that never change, has one in
  use, and is put away instead of deleted. A chat starts with exact versions.
sources:
  - design/features/gateway/definitions.md
  - crates/nessa-definitions-core/src/versions.rs
  - crates/nessa-definitions/src/application/service.rs
  - crates/nessa-definitions/src/application/starting.rs
  - crates/nessa-definitions/src/application/finding.rs
  - crates/nessa-definitions-folders/src/lib.rs
  - crates/nessa-definitions-folders/src/installs.rs
  - crates/nessa-definitions-store/src/lib.rs
  - crates/nessa-definitions-store/src/turns.rs
  - crates/nessa-conversation/src/application/service/creating/saved_starts.rs
  - crates/nessa-chat-definitions/src/turn_numbers.rs
sourceRevision: "83103685b9443b955279664cfa37e623f9714b33"
diagramLinks: {}
---
# Versions of a saved agent or skill

One chart follows one agent or skill of one person. Its identity is the person, the kind
and the name. [The feature](../../../../design/features/gateway/definitions.md) has the rules.

```mermaid
stateDiagram-v2
    [*] --> Kept: save [knows of none, fewer than 500 kept] / version 1, in use
    state Kept {
        [*] --> Open
        Open --> Open: save [knows the newest, other files] / next version, in use stays
        Open --> Open: save [knows the newest, same files] / nothing new
        Open --> Open: setInUse [version exists, knows the one in use]
        Open --> Open: setLook / no version, look recorded
        Open --> Away: setArchived true
        Away --> Open: setArchived false
    }
```

There is no way out of `Kept`: nothing is deleted. In `Away` everything can still be
read, and `save`, `setLook` and `setInUse` are refused as `definition_archived`.

## One that lies on the computer

```mermaid
stateDiagram-v2
    [*] --> New: listFound [no version has these files, nothing of that name]
    [*] --> Changed: listFound [the name is kept, no version has these files]
    [*] --> Same: listFound [a version has these files]
    [*] --> Problem: listFound [can't be read or used]
    New --> Same: addFound [knows of none, its skills are kept] / version 1, in use
    Changed --> Same: addFound [knows the newest] / next version, in use stays
    Same --> Changed: the file is edited, by anyone
```

A skill also comes with its origin, such as `cloudflare/skills`, when the record of the
program that installed it names that folder. The origin changes none of these states.

None of this is kept: each `listFound` reads the folders and compares anew. `addFound`
reads the file again and then goes the way of `save` in the first chart.

## A chat that starts with versions

```mermaid
stateDiagram-v2
    [*] --> Choosing: sessions.create with startsWith [the person themselves]
    Choosing --> [*]: not found, put away, too long or not usable / no chat
    Choosing --> Pinned: every version known / versions kept with the chat
    state Pinned {
        [*] --> Resting
        Resting --> Running: turn starts / texts read again when the agent program starts
        Running --> Running: load_skill [one of the chat's] / load counted
        Running --> Resting: turn ends / one row for its versions
    }
```

`Pinned` has no way to other versions. Putting a version's agent or skill away, or using
another version, changes nothing for a chat that is already here.

## Order

| At the same time | What happens |
|---|---|
| The policy answered, but its answer could not be kept | The call is refused as `unavailable`, and nothing is read or changed |
| Two saves that both know version 3 | One becomes version 4. The other is refused as `definition_changed`, because it did not know version 4 |
| A save and a change of the version in use | Both are made, in either order. Neither looks at what the other changes |
| A request sent again because its answer was lost | It is answered from the record of the first, and changes nothing |
| Another version is put in use while a chat is made | The chat has the one that was in use when it was looked up, and keeps it |
| A turn ends twice with the same id | The first row stays, the second is dropped |
| A file is edited between `listFound` and `addFound` | What is there at the moment of adding is saved |
| `addFound` is sent again and the file is gone or edited | The first answer again, whatever the file says now |
| A look is set while a version is saved | Both are made, neither looks at the other |
| A stop during a change | The change and its record are one write, so both are there or neither is |
