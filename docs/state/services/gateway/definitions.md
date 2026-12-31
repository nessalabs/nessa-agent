---
id: gateway-definitions
title: Versions of a saved agent or skill
kind: statechart
status: implemented
parent: gateway
summary: A saved agent or skill gets versions that never change, has one in
  use, and is put away instead of deleted.
sources:
  - design/features/gateway/definitions.md
  - crates/nessa-definitions-core/src/versions.rs
  - crates/nessa-definitions/src/application/service.rs
  - crates/nessa-definitions-store/src/lib.rs
sourceRevision: "1c2d734306b2519b4f0d579bbae4dfc3c38fab03"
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

## Order

| At the same time | What happens |
|---|---|
| The policy answered, but its answer could not be kept | The call is refused as `unavailable`, and nothing is read or changed |
| Two saves that both know version 3 | One becomes version 4. The other is refused as `definition_changed`, because it did not know version 4 |
| A save and a change of the version in use | Both are made, in either order. Neither looks at what the other changes |
| A request sent again because its answer was lost | It is answered from the record of the first, and changes nothing |
| A stop during a change | The change and its record are one write, so both are there or neither is |
