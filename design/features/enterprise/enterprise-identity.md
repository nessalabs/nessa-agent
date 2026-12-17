# Enterprise identity

## User intent

Saurav chose (2026-12-06) that the enterprise owns people, as Slack
Enterprise Grid, GitHub Enterprise Managed Users and Google Workspace do, so a
person in two organizations is one person with one sign-in, one name and one
entry in search, and leaving the company removes them everywhere. Each
organization still owns what that person may do in it.

This feature owns person records: the id, sign-in bindings, verified email,
display name and standing. Today these sit in each organization's registry
(`crates/nessa-auth/src/adapters/local/registry/external.rs`, `people.rs`), and
a hosted id is a hash of (issuer, subject), which differs between two AWS
stacks with their own user pools and does not exist for a personal gateway.
So the enterprise mints the id.

Pushback recorded with the plan: making the enterprise own people means
lifting identity out of the organization registry (stream E3, the largest
change). It was accepted because Nessa is in alpha (no migrations) and the
alternative, organizations owning people and syncing them, leaves one person
as several entries forever.

## Requirements

- **ENTID-001** [model]: An (issuer, subject) pair resolves to at most one person, and to the same person in every organization that holds the same revision.
  Model rules: enterprise-person-lifecycle#OneBindingOnePerson
- **ENTID-002** [model]: Removal is final; an organization's applied standing for a person follows revision order; an organization that has applied a suspension or removal admits no session for that person, as a member or as someone it vouches for.
  Model rules: enterprise-person-lifecycle#RemovedIsTerminal, enterprise-person-lifecycle#StandingNeverGoesBack, enterprise-person-lifecycle#RemovedNotAdmitted
- **ENTID-003** [model]: Suspension and removal take effect at once. The last enterprise admin can never be removed, suspended or demoted, checked again at commit. An organization left without an admin can always be given one through an enterprise admin's signed request naming the revision it checks against, which the organization applies itself, and that act is audited. The enterprise never writes a role.
  Model rules: enterprise-person-lifecycle#EnterpriseKeepsAnAdmin, enterprise-person-lifecycle#OrgAdminRecoverable
- **ENTID-004** [property]: The person rule (bind, rename, suspend, restore, remove, recover admin) answers by the order contracts section 3 states, from every record reachable within five changes, over a small domain of people, bindings and standings.
- **ENTID-005**: A first sign-in at any organization of an enterprise binds the person through the enterprise; a second organization sees the same person id, name and email; two organizations binding the same pair at once get one person.
  Required scenarios: first-sign-in-binds, second-org-same-person, racing-binds-one-person, roster-invite-by-email, token-claim-membership
- **ENTID-006**: Removing a person ends their visitor sessions and the statements their home organizations sign for them everywhere within the view's maximum age plus the statement lifetime, and ends their member sessions at each organization when it applies the removal: within the view's maximum age plus 5 minutes while it reaches the authority, and otherwise at its next applied view or when its admin ends the membership locally (contracts rule 6).
  Required scenarios: remove-ends-member-session, remove-ends-visitor-session, remove-while-org-disconnected, suspend-then-restore
- **ENTID-007**: Renaming, removing and restoring a person are enterprise-admin calls; inviting, setting a role and reading membership stay organization-admin calls; a non-admin is refused each.
  Required scenarios: rename-by-enterprise-admin, rename-by-org-admin-refused, set-role-by-org-admin, recover-org-admin
- **ENTID-008**: The four sign-in sources keep their meaning: a WorkOS feed and a Cognito listing sync once at the enterprise and write only standing, never a role; a roster invite binds an email to an enterprise person at first sign-in; a token claim still decides membership at the organization.
  Required scenarios: feed-at-enterprise, listing-at-enterprise, roster-at-enterprise, token-at-org

## Plan

- [x] `model` PersonLifecycle with negative controls (E0a).
- [x] `rules` the person changes of `decide` with their property test (E0b).
- [ ] `store` person store and bindings in nessa-enterprise (E1).
- [ ] `lift` remove person facts from the organization registry, split standing from role, re-home `person.*` (E3).
- [ ] `stress` step `personOffboard` (E3, E4).

## Adversarial review

See the contracts doc, section "Review". The model showed that a single-step
removal guarded by the enterprise's copy of each organization's admins can
leave an organization with no admin while publications lag, and a two-step
removal can stall forever on an offline organization. Offboarding speed wins:
removal is immediate, and admin recovery is guaranteed instead.

## Verification

Model: `docs/state/services/enterprise/person-lifecycle.md`, controls in
`scripts/state-docs/probes/person-lifecycle.mjs`.

- ENTID-004: `prop_entid_004` in `crates/nessa-enterprise/tests/decide.rs`
  walks every record reachable within five changes through bind, rename,
  suspend, restore, remove, recover admin and set admins over the small domain
  and compares each answer with an oracle written from the stated order.
