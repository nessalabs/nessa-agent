# Teams in the desktop window

The desktop pieces for enterprise piece 1, phase 7: managing teams (the
protocol's groups), choosing who owns a project, and moving work between
owners. This change adds the components and their state only. Wiring them into
Settings (Advanced mode, behind `useFeature`), the new-project flow and project
settings comes with the backend in phase 4, together with the stress e2e step
that drives them against a seeded gateway.

The approved mock is
[claude.ai/artifact/6MQvNds39wEBkiESCc8FN8](https://claude.ai/artifact/6MQvNds39wEBkiESCc8FN8).
The UI says "team"; the code and the protocol say "group".

## Module map

| File | Owns |
| --- | --- |
| `src/desktop/teams/model/team-tree.ts` | The tree read from `groups.list`: paths, subtrees, which rows show, search, how many people show |
| `src/desktop/teams/model/team-page.ts` | The team page's one state machine: rename, move and delete, each sent once and answered by sequence number |
| `src/desktop/teams/model/owner.ts` | Owner and person shapes the components take, and counts in words |
| `src/desktop/teams/ui/teams-list.tsx` | The Teams tree with Find a group |
| `src/desktop/teams/ui/radio-list.tsx` | The keyboard radio group both pickers use |
| `src/desktop/teams/ui/team-page.tsx` | One team: name as the title, ⋯ menu, People, Teams inside, Owns |
| `src/desktop/teams/ui/move-into-dialog.tsx` | Move a team into another team |
| `src/desktop/teams/ui/delete-team-dialog.tsx` | Delete, or what still has to move first |
| `src/desktop/teams/ui/owner-choices.tsx` | A list of owners to pick from (new project, move sheet) |
| `src/desktop/teams/ui/move-owner-dialog.tsx` | Move a project to another owner |
| `src/desktop/teams/ui/project-access.tsx` | Project settings › Access |
| `src/desktop/teams/preview.tsx` | Dev-only page with sample teams, served at `/teams-preview.html` |

## Team page state

Only the page's reducer decides what is being changed. The component sends a
change once for each sequence number and the answer comes back stamped with
it, so an answer for an older change is dropped.

```mermaid
stateDiagram-v2
  [*] --> idle
  idle --> renaming: rename
  idle --> moving: move
  idle --> deleting: delete
  renaming --> renaming: edit
  moving --> moving: pick
  renaming --> idle: cancel, or commit with no change
  moving --> idle: cancel
  deleting --> idle: cancel
  renaming --> sending: commit with a new valid name (seq + 1)
  moving --> sending: commit with a new parent (seq + 1)
  deleting --> sending: commit (seq + 1)
  sending --> idle: settled with this seq
  sending --> idle: refused with this seq (shows why)
  sending --> deleting: delete refused, group_has_children or group_owns_resources (lists what blocks it)
```

`team-page.test.ts` checks every event in every state: the sequence number
never goes down, only `commit` raises it, and only an answer with the current
number leaves `sending`.

The host's `onChange` resolves once the gateway has answered and the host has
read the tree again, so the page shows the new name or place from the tree it
is given. A refusal is read with `groupRefusal` and said in one short line.

## One page per team

`TeamPage` keys its state by `teamId`, so opening another team starts from
idle: a rename or refusal for the team you left never shows on the next one.

## Keyboard and focus

- The Teams tree is a list. Each team with teams inside has a disclosure
  button with `aria-expanded`; the row itself opens the team.
- Pickers (move into a team, owner choices) are one radio group with one tab
  stop and arrow, Home and End keys. A choice you can't pick is
  `aria-disabled` and skipped by the arrows.
- The ⋯ menu would hand focus back to its button when it closes. When the pick
  started a rename or opened a dialog, the page keeps focus there instead: the
  rename field takes it as soon as it shows and selects the name, and a dialog keeps its own.
- When a rename, move or delete ends and nothing else holds focus, focus goes
  back to the ⋯ button.
- A dialog can't be closed while its change is being sent.

## Limits and refusals

The client retypes none of the gateway's rules. Names are trimmed and must not
be blank; anything else about a name is the gateway's to refuse. The move
dialog lists every team and starts on where the team is now: moving the root,
into itself or a team inside it, or too deep is the gateway's to refuse with
`group_root_fixed`, `group_cycle` or `group_too_deep`. `ui/refusal-text.ts` gives
every generated `GroupErrorCode` its line, so a new code fails the type check
until it has one; `invalid_request` blames the name only for a rename. Owner
moves on the Access page are not group calls, so a failed one says only that it
didn't go through.

Who may do what is the gateway's too. Every team has the ⋯ menu, the root
included: the gateway refuses moving or deleting the root. The delete dialog
first only asks; when the gateway refuses with `group_has_children` or
`group_owns_resources`, the page shows the teams inside or the work the team
owns, with Open or Move… beside each, and Delete to try again. Remove shows
for a person only when the host passes `onRemovePerson` and does not mark
them `removable: false`.

### Why the client cannot guess

Review twice found the client deciding what the gateway decides: first
whether a team could be deleted, then where a team could move. Both started
because the model had the whole tree, so the rule seemed easy to work out on
the client. Nothing on the client now asks "may": the model only describes the
tree, and every change goes to the gateway and comes back settled or refused.
Two checks keep it that way:

- `teams-ui.test.tsx` "leaves every rule to the gateway" sends every team into
  every team, and deletes every team, through the page itself. Any client-side
  filtering or disabled choice fails it.
- `scripts/architecture/teams-gateway-rules.mjs` refuses a `group_*` refusal
  code anywhere in the teams module except the files that read the gateway's
  answer (`team-page.ts`, `refusal-text.ts`) and the preview's stand-in
  gateway. Naming a code anywhere else would mean predicting a refusal.

Browser check: `verification/desktop/scripts/teams.mjs` (dev server only).
