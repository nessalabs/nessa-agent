---
id: desktop-agents-and-skills
title: Change an agent or a skill in Settings
kind: statechart
status: implemented
parent: desktop-workspace
summary: Settings › Agents and skills reads what the gateway has saved, keeps
  one draft while its page is open, and adds what lies on the computer one by
  one, skills first.
sources:
  - design/features/desktop/agents-and-skills.md
  - src/desktop/settings/definitions/application/ports.ts
  - src/desktop/settings/definitions/application/changes.ts
  - src/desktop/settings/definitions/application/desk.ts
  - src/desktop/settings/definitions/adapters/definitions-gateway.ts
  - src/desktop/settings/definitions/model/found.ts
  - src/desktop/settings/definitions/ui/definitions-context.tsx
  - src/desktop/settings/definitions/ui/definitions-tab.tsx
  - src/desktop/settings/definitions/ui/one-page.tsx
  - src/desktop/settings/definitions/ui/found-page.tsx
sourceRevision: 800e4d5457f0fdd7059e665bcc287e24045586b4
diagramLinks: {}
---
# Change an agent or a skill in Settings

The gateway owns what is saved ([its chart](../../gateway/definitions.md)). The page
owns only one draft for each gateway. It is kept when the page is left and is there again on return,
until it is saved, cancelled or Nessa is closed. [The
feature](../../../../../design/features/desktop/agents-and-skills.md) has the rules.

```mermaid
stateDiagram-v2
    [*] --> Shown: open one / read its text in the version in use
    Shown --> Draft: Edit
    [*] --> Draft: New [name not used yet] / nothing saved
    Draft --> Shown: Cancel [nothing changed]
    Draft --> Discarding: Cancel [changed]
    Discarding --> Draft: Keep editing
    Discarding --> Shown: Discard
    Draft --> Saving: Save / only what changed, and the newest version it knows
    Saving --> Shown: saved / version in use stays
    Saving --> Shown: saved and used / new version in use
    Saving --> Shown: saved, not used / offered for use
    Saving --> Draft: refused / say why
    Saving --> Unanswered: no answer / say so
    Unanswered --> Saving: Save / the same request first, then what was typed since
    Draft --> Saving: Save [someone saved a newer version] / named first, then replaced
    Draft --> Draft: page left and opened again
    Unanswered --> Discarding: Cancel
```

A new one is in use from its first save, and its look is saved right after its text. If
only the look fails, the text stays saved and a notice says so. The list is read again
after every answer, also after a refusal.

## Adding what lies on the computer

```mermaid
sequenceDiagram
    participant P as Person
    participant S as Settings
    participant G as Gateway
    P->>S: Add one, or Add all skills or all agents
    loop the skills an agent names first
        S->>G: add this one, by its id and the newest version known
        G-->>S: added, or why not
    end
    S->>G: read the list and the computer again
    S-->>P: back to the list, or what is left with its reason
```

One is added at a time, because an agent is refused until the skills it names are saved.
Found ones are shown by publisher, from the origin the gateway tells, and "Add all" of one
group adds only that group.
Skills and agents each have their own page (`found` in the desk's place). Leaving it
lets the one under way finish and starts no other; if it fails, a notice says so, as for
a skill that came with an agent. No answer is told as a failure; the next press sends the same request id, so it is added once.
