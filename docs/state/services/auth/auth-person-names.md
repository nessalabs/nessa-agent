---
id: auth-person-names
title: Name the people of an organization
kind: statechart
status: reference
parent: auth
summary: Each person in an organization has one display name, kept by the auth
  registry beside their principal. Only an org admin gives a name, when they
  register the person, and only an org admin changes it later, their own
  included. A rename read at an older registry revision is refused, and a named
  person is never left without a name.
sources:
  - docs/state/tla/services/auth/PersonNames.tla
  - crates/nessa-auth/src/domain/person_name.rs
  - crates/nessa-auth/src/application/people_admin.rs
  - crates/nessa-auth/src/adapters/local/registry/people.rs
  - crates/nessa-auth/src/adapters/local/registry/external.rs
  - crates/nessa-auth/src/adapters/cedar/policies.cedar
  - crates/nessa-gateway-people/src/people/changes.rs
  - crates/nessa-server/src/composition/account_name.rs
  - src/conversation/model/person-name.ts
  - crates/nessa-gateway/src/product/conversation.rs
  - src/conversation/ui/transcript-note.tsx
  - src/desktop/teams/model/team-page.ts
diagramLinks: {}
model:
  spec: tla/services/auth/PersonNames.tla
  config: tla/services/auth/PersonNames.cfg
  steps:
    Init: The admin was named at bootstrap from the computer account's full name;
      the member is not registered yet.
    Register: An admin registers a person with credentials.issue and gives their name.
    BeginRename: Someone reads the registry revision a rename will name.
    Rename: An admin renames a registered person when the revision is still current;
      anyone else, or an older revision, changes nothing.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-04T18:22:44.538Z
  config: tla/services/auth/PersonNames.cfg
  modelDigest: 65578cd62b927a2b7e6f58a247f3d2d4932a8c3bccb4587952dcb407aee85891
  states: 662
  held:
    - TypeOK
    - OnlyAdminsName
    - NamedStayNamed
    - NoLostEdit
  broke: []
  unchecked: []
---
# Name the people of an organization

The auth registry owns each person's display name, on their principal record. It is the one place a name is made, changed and read: every answer that lists people (`shares.getCandidates`, `owners.listPeople`, `groups.listMembers`) reads it from the registry at the revision the answer was made from, and no window or store keeps a name of its own.

A name is given when an org admin registers the person (`credentials.issue` for a human carries `principal.displayName`). The owner a gateway is bootstrapped for is named from the computer account's full name, falling back to its login name. After that, only an org admin renames anyone, themselves included, with `principal.rename` naming the registry revision it read. In a personal setup the owner is that organization's only admin, so they can still rename themselves. A member cannot.

How a window drops an older people answer belongs to the views that read those answers: [Add and remove a team's people](../desktop/workspace/team-members.md) and [Share a chat, project or issue](../desktop/workspace/share-dialog.md). Names add no new reader rule.

## Behavior

```mermaid
stateDiagram-v2
    [*] --> Unregistered
    Unregistered --> Named: admin credentials.issue with displayName
    Named --> Fenced: principal.rename naming revision N
    Fenced --> Named: caller not an org admin, forbidden, nothing changed
    Fenced --> Named: revision moved, revision_moved, nothing changed
    Fenced --> Named: name empty or too long, invalid_request, nothing changed
    Fenced --> Named: saved with its transition, revision N + 1
```

| Step | What happens |
| --- | --- |
| Bootstrap | The owner's principal gets the computer account's full name (its login name when that is empty). |
| `credentials.issue` | A human principal registered for the first time must carry `displayName`. Issuing again for a principal the registry holds keeps its name; a different name is a conflict, not a rename. |
| Hosted sign-in | A person an identity provider signs in ([membership sources](auth-membership-sources.md)) is not registered by `credentials.issue`. Their first name is the invite's, else the provider profile's, else the name the provider's member list gave them, and it is written only while they have none: at the sign-in that creates the principal, or at a later sign-in with its own record (before: none, initiator: the person). A name that is not valid is no name. After that only `principal.rename` changes it. |
| `principal.rename` | Cedar `principal.rename` allows an org admin only. Saved when the revision is current, with its cause and initiator, as revision N + 1. |
| Names | Trimmed, 1 to 64 characters, no control characters. |
| Readers | Each people answer carries `displayName` for every person it lists. |
| Comment authors | A conversation view names each comment left through a share (`notes[].author.personName`) from the reader's own organization registry as the view is read: the gateway joins it in `read_view`, the one path every view read and subscription frame takes. A person the registry does not hold for that organization, or a registry that cannot be read, gets no name, and the window shows `personName`'s fallback, never the id. The same read sets `author.you` on the notes the reader left, so their own comment reads You, as it does everywhere else. A rename shows the next time the view is read. |

## Rules

- `OnlyAdminsName`: every name was given or changed by an org admin.
- `NoLostEdit`: a rename never applies over a revision it did not read.
- `NamedStayNamed`: a registered person always has a name.

The model has only people an admin registers. A hosted person is outside it: their first name may come from the provider's profile and not from an admin, and they have no name until an invite or a profile gives one, so `OnlyAdminsName` and `NamedStayNamed` as worded hold for registered people only. Renames follow all three rules for everyone.

## Verification

- The model: `PersonNames.tla`, 4 negative controls in `scripts/state-docs/probes/person-names.mjs` (a member renames, a rename from an older revision applies, a member registers, a rename clears a name).
- The registry: `people_tests.rs` (a stale revision is refused, a rename survives reopening, an outsider is not found, a new human needs a name, a reissue keeps the name and refuses a different one).
- The gateway: `tests/product/people.rs` (an admin renames anyone, themselves included, at the revision they read; a member is refused for everyone, themselves included; share candidates carry names and match a query by name).
- A hosted person's first name: `external_tests.rs` (a profile name is written once and never overwritten; a listed name reaches the principal made later) and `roster_tests.rs` (the invite's name wins over the token's; an invalid name is no name).
- The registry's `names` read: `people_tests.rs` (members are named; an outsider and another organization are not).
- Comment authors: `note_names` in `product/conversation.rs` (a held name is set, an unheld one cleared, `you` only on the reader's own); `transcript-note.test.tsx` (a comment shows its name, and the fallback, never the id, without one).
- The window: `personName` in `conversation/model/person-name.ts` is the one place a name or its fallback is chosen, for the desktop window and the transcript alike, held by `scripts/architecture/person-names.mjs`. The team page's `naming` state in `team-page.ts` sends one rename at the revision Settings read.
- Stress: the `teams` step renames the person from their row and names them back, reading each name from the registry; `resourceShareUse` checks a comment through a share reads `<name> commented:` in the owner's window and `You commented:` in the sharee's, never the id.
