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
  `credential.manage`, `conversation.read` and the permissions of a person's own
  work, never `environment.serve`".
- [Product names](../gateway/product-names.md#permissions): "No credential can do
  more after the rename. Each new permission stands for one decision of today's
  policy: the same grant, the same conditions, the same exceptions."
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
  - a stored person, agent or integration may still hold `conversation.write`, which admits nothing;
  - an app identity is held only by an integration on the app path, and the app path holds nothing else;
  - a peer gateway holds only conversation reads and environment serving;
  - a webhook holds only an integration's conversation reads.
  Required scenarios: person-holds, administration-not-product, app-author-stored, old-word-stored, app-identity-only, peer-holds, webhook-reads-only
- **AUTHZ-004**: A member credential is issued to a person, agent or integration. An admin credential is issued only on bootstrap, provision, recovery, window and external sign-in. A webhook's credential goes only to an integration.
  Required scenarios: member-issued, admin-issued-on-its-paths, webhook-integration-only
- **AUTHZ-005**: A product session enters only for an active membership issued by a product path, and only in its own organization. An app session enters only as an active member issued by the app with its app identity.
  Required scenarios: product-session-enters, session-stays-in-organization, app-session-enters
- **AUTHZ-006**: An app calls only the methods its rights name. It never calls with an environment or linked-files ask, and with a full-access or channel ask only while it holds `chats.change.everywhere`. It stays within 10,000 conversations created and 32 running.
  Required scenarios: app-calls-its-right, app-method-without-a-right, app-asks-refused, app-within-limits

- **AUTHZ-007**: Everything a person works with has its own permission, `<what>.read` or `<what>.change`. A method asks for one of them, and a credential that holds one can do that and nothing else.
  Required scenarios: one-permission-one-thing, work-is-what-methods-ask, old-owner-credential-loads-and-recovers
- **AUTHZ-008**: A credential that does all of a person's own work holds every one of those permissions: the owner's, the desktop window's, `nessa mcp`'s, a browser's, a hosted person's and an outside app's key for chats. The owner's phone holds only what the methods its app may call ask for.
  Required scenarios: holds-all-work, a-first-sign-in-holds-all-work, phone-holds-what-it-calls, a-person-holds-only-listed-permissions, a-phone-paired-before-the-split-reads-back, a-pairing-is-read-back-with-what-it-gave, an-old-phone-is-no-share-target

### Eighteen permissions in place of one

`conversation.write` used to stand for all of a person's own work: 174 methods,
from sending a message to renaming a colleague. It is gone, and an old credential
that holds it can do none of that work. The registry still opens with one in it, so
the owner can recover, and a phone paired before stays listed until it is removed and
paired again. No path issues the old word, and nothing turns an old
credential into a new one: a person of a hosted gateway who signed in before the split
needs that gateway's registry reset. These are in its place. The list is
`permissions` in `protocol/product/names.json`, the entries with
`"holder": "work"`, and the generator writes it for Rust and TypeScript.

| Permission | What it allows | Methods |
| --- | --- | --- |
| `agents.change` | Change the coding agents and their accounts. | 6 |
| `artifacts.change` | Change artifacts and folders. | 17 |
| `docs.change` | Change docs people edit together. | 2 |
| `issues.change` | Change issues. | 13 |
| `issues.read` | Read issues. | 8 |
| `organization.change` | Change the organization and who is in it. | 22 |
| `organization.read` | Read the organization and who is in it. | 13 |
| `plugins.change` | Use the MCP apps a session shows: call their tools, send their messages. | 5 |
| `projects.change` | Change projects. | 9 |
| `projects.read` | Read projects. | 8 |
| `records.change` | Change the plugin's own records. | 2 |
| `sessions.change` | Change sessions. | 28 |
| `sessions.read` | Read sessions. | 19 |
| `sharing.change` | Change shares, offers and guests. | 5 |
| `sharing.read` | Read shares, offers and guests. | 8 |
| `voice.change` | Start, keep and end a voice call. | 3 |
| `window.change` | Report what the window shows, and arrange it. | 5 |
| `window.read` | Read the desktop window. | 1 |

A credential issued now can do what one issued before the split could, no more and no
less. What the owner's phone holds is the list
`ownerPhone` in the same file.

## Expected outcomes

Each row's answer follows from a source above. None needed a decision.

| Row | Who asks what | Today | Source |
| --- | --- | --- | --- |
| A1 | A gateway holds `server.read`, `credential.manage` or a permission of a person's own work | refused | Peer gateways: "and nothing else" |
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
  `work.permission` and `issue.admin`. `MembershipRole` has no third role,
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

- `crates/nessa-auth/src/adapters/cedar/policy_table_tests.rs`: `spec_authz_00N_*`
  and `every_access_policy_mutant_breaks_a_row`.
- `crates/nessa-policy-table/src/tests.rs`:
  `a_declared_equivalent_passes_only_while_it_survives`.
- `crates/nessa-auth/src/adapters/cedar/evaluator_tests.rs` holds the
  evaluator's identity and snapshot checks, and one permission against each other.
- `crates/nessa-auth/src/adapters/local/registry.rs`, `external_tests.rs` and
  `pairing/owner_phone_purpose_tests.rs` open registries written before the split, and
  `crates/nessa-auth/tests/domain/pairing/disclosure.rs` checks what a pairing gave.
- `src/desktop/workspace/adapters/gateway/sharing-gateway.test.ts` holds the share targets.
