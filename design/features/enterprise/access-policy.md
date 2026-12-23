# Gateway access policy

## User intent

An organization runs a gateway that people, agents, integrations, apps,
webhooks and peer gateways reach with credentials. An admin hands out only the
access each one needs, and the gateway allows only that. A member uses what
their credential grants. Only an admin manages people, teams, credentials,
usage and limits. An app made by a person acts only through the few calls its
capabilities name, and stays within its limits. A webhook only reads. A peer
gateway only reads conversations and serves an environment. Nothing reaches
across organizations.

Sources, each quoted where a rule below rests on it:

- [Peer gateways](../../../docs/design/auth/peer-gateways.md), on what a
  principal kind can hold: "`hold.peer` lets a gateway hold
  `conversation.read` and [...] `environment.serve`, and nothing else;
  `hold.person` lets a person, agent or integration hold `server.read`,
  `credential.manage`, `conversation.read` and `conversation.write`, never
  `environment.serve`".
- [Cedar primer](../../../docs/design/auth/cedar-primer.md) §6: "an issue over
  the product protocol cannot hand out an admin membership or the
  `credential.manage` grant, while the local operator's bootstrap, surface
  provisioning and owner recovery can".
- [Scoped authentication](../../../docs/design/auth/scoped-authentication.md):
  "An administrator is an active member with the admin role", roles are
  "`admin | member` initially", and "Teams and custom roles are deferred".

## Observations and assumptions

- The policy is `crates/nessa-auth/src/adapters/cedar/policies.cedar`.
- Before Cedar is asked, the evaluator checks that the session and its
  snapshot name the same identity. A credential's grants always name its own
  organization (`Credential::new` refuses anything else).
- Roles are `member` and `admin` (`MembershipRole`). A role-check conjunct that
  only tells those two apart from a third role decides nothing today. The table
  declares those conjuncts equivalent, and a third role must come with rows of
  its own.

## Requirements

- **AUTHZ-001**: A gateway action is allowed only to an active member of the resource's organization whose role takes it and whose credential grants it on that resource.
  Required scenarios: granted-role-allowed, other-role-refused, inactive-refused, ungranted-refused, other-organization-refused
- **AUTHZ-002**: An app credential is issued only for an app with a recorded owner, by an admin whose credential manages credentials and who is that owner or holds the owner's panel.
  Required scenarios: app-owner-issues, other-admin-refused-app, ownerless-app-refused, member-cannot-issue-app, ungranted-admin-cannot-issue-app
- **AUTHZ-003**: A credential holds only what its holder and path allow:
  - people hold the person actions, but administration never on the product path;
  - a stored integration holds app authoring;
  - an app identity is held only by an integration on the app path, and the app path holds nothing else;
  - a peer gateway holds only conversation reads and environment serving;
  - a webhook holds only an integration's conversation reads.
  Required scenarios: person-holds, administration-not-product, app-author-stored, app-identity-only, peer-holds, webhook-reads-only
- **AUTHZ-004**: A member credential is issued to a person, agent or integration. An admin credential is issued only on bootstrap, provision, recovery, window and external sign-in. A webhook's credential goes only to an integration.
  Required scenarios: member-issued, admin-issued-on-its-paths, webhook-integration-only
- **AUTHZ-005**: A product session enters only for an active membership issued by a product path, and only in its own organization. An app session enters only as an active member issued by the app with its app identity.
  Required scenarios: product-session-enters, session-stays-in-organization, app-session-enters
- **AUTHZ-006**: An app calls only the methods its rights name. It never calls with an environment or linked-files ask, and with a full-access or channel ask only while it holds `chats.change.everywhere`. It stays within 10,000 conversations created and 32 running.
  Required scenarios: app-calls-its-right, app-method-without-a-right, app-asks-refused, app-within-limits

## Expected outcomes

Each row's answer follows from a source above. None needed a decision.

| Row | Who asks what | Today | Source |
| --- | --- | --- | --- |
| A1 | A gateway holds `server.read`, `credential.manage` or `conversation.write` | refused | Peer gateways: "and nothing else" |
| A2 | A person holds `environment.serve` | refused | Peer gateways: "never `environment.serve`" |
| A3 | An admin credential issued over the product path | refused | Cedar primer: "cannot hand out an admin membership" |
| A4 | `credential.manage` held on the product path | refused | Cedar primer: "or the `credential.manage` grant" |
| A5 | An admin credential issued on bootstrap, provision or recovery | allowed | Cedar primer: "the local operator's bootstrap, surface provisioning and owner recovery can" |
| A6 | A disabled admin manages people | refused | Scoped authentication: "an active member with the admin role" |

## Plan

- [x] `policy-table` A table over the evaluator's own ports (`evaluate`,
  `may_hold`, `may_issue`) with typed facts, one test per scenario, and a
  mutation test that every mutant of the policy file breaks a row or is
  declared equivalent with its reason (`nessa-policy-table`).

## Adversarial review

The mutation table drops and flips each policy, and drops each condition, each
top-level operand and each member of a set literal. Six mutants survive and are
declared equivalent:

- **The role conjuncts** of `server.read`, `conversation.read`,
  `conversation.write` and `issue.admin`. `MembershipRole` has no third role,
  and `issue.member` already issues a member on every admin path.
- **The kind and action operands of `hold.app_identity`**, which repeat
  `hold.app_only`. That forbid refuses everything on the app path except an
  integration's app identity.

The first table had edited the policy to remove that repetition. Review
pointed out that any change to the policy file changes the receiver profile
digest, which resets every paired receiver's access epoch on upgrade. The table
crate now takes declared equivalents instead, and the policy is unchanged.

Mutants that drop a `has` guard do not validate in strict mode, so the table
lists them as not building.

## Verification

- `crates/nessa-auth/src/adapters/cedar/policy_table.rs`: `spec_authz_00N_*`
  and `every_access_policy_mutant_breaks_a_row`.
- `crates/nessa-policy-table/src/tests.rs`:
  `a_declared_equivalent_passes_only_while_it_survives`.
- `crates/nessa-auth/src/adapters/cedar/evaluator_tests.rs` holds the
  evaluator's identity and snapshot checks.
