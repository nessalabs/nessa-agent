# Gateway access policy

## User intent

An organization runs a gateway that people, agents, integrations, apps,
webhooks and peer gateways reach with credentials. An admin hands out only the
access each one needs, and the gateway allows only that. A member uses what
their credential grants. Only an admin manages people, teams, credentials,
usage and limits. An app made by a person acts only through the few calls its
capabilities name, within its limits. A webhook only reads. A peer gateway only
reads conversations and serves an environment. Nothing reaches across
organizations.

Sources:

- [Credential](../../../docs/state/services/auth/auth-credential.md) and
  [admission](../../../docs/state/services/auth/auth-admission.md): what a
  credential may hold and who may be issued one.
- [Scoped authentication](../../../docs/design/auth/scoped-authentication.md)
  and the [Cedar primer](../../../docs/design/auth/cedar-primer.md): one policy
  file, every decision named by its `@id`, any evaluation error denies.

## Observations and assumptions

- The policy is `crates/nessa-auth/src/adapters/cedar/policies.cedar`.
- The evaluator checks before Cedar is asked that the session and its snapshot
  name the same identity. It hands Cedar the membership's role and activity,
  the credential's grants and how it was issued, and the resource's attributes.
  These rules hold for those facts as read.
- Roles today are `member` and `admin`. A role outside them is refused
  everything a role decides.

## Requirements

- **AUTHZ-001**: A gateway action is allowed only to an active member of the resource's organization whose role takes it and whose credential grants it on that resource of that organization.
  Required scenarios: granted-role-allowed, other-role-refused, unknown-role-refused, inactive-refused, ungranted-refused, other-organization-refused
- **AUTHZ-002**: An app credential is issued only by an admin who owns the app, or holds its panel.
  Required scenarios: app-owner-issues, other-admin-refused-app
- **AUTHZ-003**: A credential holds only what its holder and path allow:
  - people hold the person actions, but administration never on the product path;
  - a stored integration holds app authoring;
  - the app path holds only an integration's app identity;
  - a peer gateway holds only conversation reads and environment serving;
  - a webhook holds only an integration's conversation reads.
  Required scenarios: person-holds, administration-not-product, app-author-stored, app-identity-only, peer-holds, webhook-reads-only
- **AUTHZ-004**: A member credential is issued to a person, agent or integration. An admin one is issued only on bootstrap, provision, recovery, window and external sign-in. A webhook's goes only to an integration.
  Required scenarios: member-issued, admin-issued-on-its-paths, unknown-role-refused, webhook-integration-only
- **AUTHZ-005**: A product session enters only from a product issuance. An app session enters only as an active member issued by the app with its app identity.
  Required scenarios: product-session-enters, app-session-enters
- **AUTHZ-006**: An app calls only the methods its capabilities name, never with a full-access, channel, environment or linked-files ask, and within 10,000 conversations created and 32 running.
  Required scenarios: app-calls-its-capability, app-asks-refused, app-within-limits

## Adversarial review

Every policy is checked by the mutation table: each policy dropped and flipped,
each condition dropped, each top-level operand dropped and each member of a set
literal dropped. Two kinds of mutant were left at first:

- **The role conjuncts.** They survived because every row used `member` or
  `admin`. Rows with a role outside them now hold the conjuncts.
- **`hold.app_identity` naming its kind and action.** This repeated
  `hold.app_only`, which already refuses everything on the app path but an
  integration's app identity. The permit now names only the path, and the
  forbid is the one place that decides what the app path holds.

Mutants that drop a `has` guard do not validate in strict mode, so the table
lists them as not building.

## Verification

- `crates/nessa-auth/src/adapters/cedar/policy_table.rs` has one test per
  scenario (`spec_authz_00N_*`) and `every_access_policy_mutant_breaks_a_row`.
- `crates/nessa-auth/src/adapters/cedar/evaluator_tests.rs` checks the
  evaluator's typed facts: identity matching, grants and snapshots.
