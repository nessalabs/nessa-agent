# Enterprise identity

## User intent

Saurav chose (2026-12-06) that the enterprise owns people, as Slack
Enterprise Grid, GitHub Enterprise Managed Users and Google Workspace do, so a
person in two organizations is one person with one sign-in, one name and one
entry in search, and leaving the company removes them everywhere. Each
organization still owns what that person may do in it.

This feature owns person records: the id, sign-in bindings, verified email,
display name and standing. Today these sit in each organization's registry
(`crates/nessa-auth-adapters/src/local/registry/external.rs`, `people.rs`), and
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
- **ENTID-009** [model]: Signing in through the enterprise binds each person once and admits sessions only when a view at or after the bind revision lists the person Active while the follower is caught up (or from the held view during an outage). With a follower, a person it has never listed is told to try again and the follower is nudged; a person the provider delisted or an admin suspended is refused.
  Model rules: enterprise-identity-lift#PrincipalIsPerson, enterprise-identity-lift#AdmitOnlyListedActive, enterprise-identity-lift#NoServeOut, enterprise-identity-lift#NoBindForRemoved, enterprise-identity-lift#RemovalReachesView, enterprise-identity-lift#FirstSignInListed, enterprise-sign-in-catch-up#NoAdmitBehindProvider, enterprise-sign-in-catch-up#NoBindForGonePair, enterprise-sign-in-catch-up#NoOutageLockout
- **ENTID-010** [model]: Provider listing and role facts are kept separate from enterprise admin standing decisions and organization membership roles; an admin decision holds against later provider updates, a locally ended membership stays ended, and the organization's last admin is kept against provider demotion.
  Model rules: enterprise-person-facts#AdminDecisionHolds, enterprise-person-facts#LocalEndHolds, enterprise-person-facts#RoleIsTheOrgs, enterprise-person-facts#LastAdminKept
- **ENTID-011** [model]: An enterprise of one keeps its record, signing keyring and link state across restarts, follows deployment sign-in settings, and refuses to start when stores are out of step.
  Model rules: enterprise-of-one-restart#PersonStable, enterprise-of-one-restart#ViewsApply, enterprise-of-one-restart#FollowsPinnedEnterprise, enterprise-of-one-restart#ViewNeverGoesBack, enterprise-of-one-restart#SourceFollowsSettings, enterprise-of-one-restart#RefusesOnlyOnLoss
  Required scenarios: restart-keeps-bound-person-id, record-lost-with-link-refused, revision-rollback-refused, keyring-missing-with-link-refused, keyring-rotated-reaches-new-key-and-rollback-refused, link-lost-alone-repins, settings-change-updates-identity
- **ENTID-012**: A person whose sign-in or provider gives no name is called "Unnamed person", and an organization with no name "Organization", never by an internal ID. A name the enterprise already holds is kept when a later sign-in gives none.

- **ENTID-013** [property]: A person's id is derived from the sign-in they were first seen with, so every organization that sees the same sign-in gives the same id before any of them joins, and a person with an account at two organizations does not stop the second from joining by being held already (only ENTORG-034's standing rule can). Different sign-ins give different ids. A person an enterprise already holds keeps their id whatever sign-ins they add.
  Required scenarios: one-sign-in-is-one-person-everywhere, second-organization-joins-with-a-shared-person

## Plan

- [x] `model` PersonLifecycle with negative controls (E0a).
- [x] `rules` the person changes of `decide` with their property test (E0b).
- [x] `models` IdentityLift, SignInCatchUp, PersonFacts and OfOneRestart with negative controls (ENT-3a).
- [x] `of-one` durable enterprise-of-one store, keyring, link store, start checks and `SetOwnIdentity` (ENT-3a).
- [ ] `lift` remove person facts from the organization registry, split standing from role, re-home `person.*` (E3).
- [ ] `stress` step `personOffboard` (E3, E4).

## Adversarial review

See the contracts doc, section "Review". The model showed that a single-step
removal guarded by the enterprise's copy of each organization's admins can
leave an organization with no admin while publications lag, and a two-step
removal can stall forever on an offline organization. Offboarding speed wins:
removal is immediate, and admin recovery is guaranteed instead.

## Verification

Models: `docs/state/services/enterprise/person-lifecycle.md`,
`docs/state/services/enterprise/identity-lift.md`,
`docs/state/services/enterprise/sign-in-catch-up.md`,
`docs/state/services/enterprise/person-facts.md`,
`docs/state/services/enterprise/of-one-restart.md`.

- ENTID-004: `prop_entid_004` in `crates/nessa-enterprise/tests/decide.rs`
  walks every record reachable within five changes through bind, rename,
  suspend, restore, remove, recover admin and set admins over the small domain
  and compares each answer with an oracle written from the stated order.
- ENTID-011: `spec_entid_011_*` in `crates/nessa-server/src/composition/enterprise_link.rs`
  exercise durable SQLite enterprise-of-one restart, `SetOwnIdentity`,
  keyring rotation and rollback refusal, missing record/keyring refusal,
  revision rollback refusal, and link-store-lost-alone re-pinning.
- ENTID-012: `spec_entid_012_*` in `crates/nessa-enterprise/tests/link/link_tests.rs`, `any_organization_id_and_name_found_an_enterprise_of_one` in `crates/nessa-enterprise/src/link/tests.rs`
- ENTID-013: `spec_entid_013_*` in `crates/nessa-enterprise/src/domain/values.rs`
  and `crates/nessa-enterprise/tests/decide.rs`
