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
  - crates/nessa-definitions-store/src/lib.rs
  - crates/nessa-definitions-store/src/turns.rs
  - crates/nessa-conversation/src/application/service/creating/saved_starts.rs
  - crates/nessa-chat-definitions/src/turn_numbers.rs
sourceRevision: "77bce128d5c46357a3a08c118956137eff516aff"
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
        Open --> Away: setArchived true
        Away --> Open: setArchived false
    }
```

There is no way out of `Kept`: nothing is deleted. In `Away` everything can still be
read, and `save` and `setInUse` are refused as `definition_archived`.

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
| A stop during a change | The change and its record are one write, so both are there or neither is |
