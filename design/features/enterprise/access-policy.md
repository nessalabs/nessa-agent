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
  `sessions.history` and `artifacts.read` and [...] `environment.serve`, and
  nothing else; `hold.person` lets a person, agent or integration hold
  the permissions of administration, of reading and of a person's own work,
  never `environment.serve`".
- [Product names](../gateway/product-names.md#permissions): "Each
  permission stands for one decision of the policy: the same grant, the same
  conditions, the same exceptions."
- [Cedar primer](../../../docs/design/auth/cedar-primer.md) §6: "an issue over
  the product protocol cannot hand out an admin membership or a
  permission of administration, while the local operator's bootstrap, surface
  provisioning and owner recovery can".
- [Scoped authentication](../../../docs/design/auth/scoped-authentication.md):
  "An administrator is an active member with the admin role", roles are
  "`admin | member` initially", and "Teams and custom roles are deferred".

## Observations and assumptions

- The policy is `crates/nessa-auth-adapters/src/cedar/policies.cedar`.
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
- **AUTHZ-002**: An app credential is issued only for an app with a recorded owner, by an admin whose credential holds `plugins.manage` and who is that owner or holds the owner's panel.
  Required scenarios: app-owner-issues, other-admin-refused-app, ownerless-app-refused, member-cannot-issue-app, ungranted-admin-cannot-issue-app
- **AUTHZ-003**: A credential holds only what its holder and path allow: people hold the person actions, but administration never on the product path; an app identity is held only by an integration on the app path, and the app path holds nothing else; a peer gateway holds only conversation reads and environment serving; a webhook holds only an integration's conversation reads.
  Required scenarios: person-holds, administration-not-product, app-identity-only, peer-holds, webhook-reads-only
- **AUTHZ-004**: A member credential is issued to a person, agent or integration. An admin credential is issued only on bootstrap, provision, recovery, window and external sign-in. A webhook's credential goes only to an integration.
  Required scenarios: member-issued, admin-issued-on-its-paths, webhook-integration-only
- **AUTHZ-005**: A product session enters only for an active membership issued by a product path, and only in its own organization. An app session enters only as an active member issued by the app with its app identity.
  Required scenarios: product-session-enters, session-stays-in-organization, app-session-enters
- **AUTHZ-006**: An app calls only the methods its rights name. It never calls with an environment or linked-files ask, and with a full-access or channel ask only while it holds `sessions.change.everywhere`. It stays within 10,000 conversations created and 32 running.
  Required scenarios: app-calls-its-right, app-method-without-a-right, app-asks-refused, app-within-limits

- **AUTHZ-007**: Everything a person reads, works with or administers has its own permission. Those of administration count only for an active admin. A method asks for one of them, and a credential that holds one can do that and nothing else.
  Required scenarios: one-permission-one-thing, work-is-what-methods-ask, administration-is-an-admins
- **AUTHZ-008**: A credential that does all of a person's own reading and work holds every one of those permissions: the owner's, the desktop window's, `nessa mcp`'s, a hosted person's and an outside app's key for chats. The owner's phone holds every permission its owner does, administration included, and any other paired device only what a paired reader may call.
  Required scenarios: holds-all-work, a-first-sign-in-holds-all-work, phone-holds-what-its-owner-holds, a-person-holds-only-listed-permissions, a-pairing-is-read-back-with-what-it-gave, an-old-phone-is-no-share-target
- **AUTHZ-009**: A permission the gateway does not know allows nothing, is said once in its log and never stops it from starting. The gateway names, in the list of credentials, each one to make again: one with no permission it knows, or a paired device that no longer holds what its pairing gave. Such a device is refused at sign-in, still belongs to the person it was linked to until it is removed, and can be paired again.
  Required scenarios: a-word-is-known-when-someone-may-be-given-it, every-kind-and-path-is-asked, a-credential-with-an-unknown-word-loads-and-recovers, a-phone-whose-signed-words-changed-loads-and-is-refused, a-webhook-with-an-unknown-word-loads-and-can-be-removed, an-unfinished-webhook-with-an-unknown-word-does-not-stop-the-start, a-linked-gateway-with-an-unknown-word-keeps-its-link, a-window-joins-a-panel-with-an-unknown-word-without-it, made-again-is-listed

- **AUTHZ-010**: When a gateway that sets itself up starts, the credentials Nessa made for this computer hold every permission this Nessa gives them: the owner's, the desktop window's, `nessa mcp`'s and those of signed-in browsers and computers acting as the window. What is missing is added to the same credential, so nobody signs in again, and each addition is recorded with its time and cause. One whose permissions a person chose, a surface of another name, and one that ended or ran out keep what they hold.
  Required scenarios: an-updated-nessa-gives-its-own-credentials-what-is-new, each-change-is-recorded, what-a-person-chose-stays, a-browser-keeps-the-choice-after-the-window-ran-out, a-window-that-was-no-admin-stays-so, an-ended-one-stays-as-it-was, an-updated-gateway-lets-its-window-do-what-is-new

### One permission for each thing, in place of four

`conversation.write`, `conversation.read` and `server.read` used to stand for a
person's own work and reading: about 216 methods, from sending a message to listing the
gateway's agents. `credential.manage` stood for administration, with eleven names beside
it that asked for the same grant. These are in their place. The list is `permissions` in
`protocol/product/names.json`, the entries with a `holder`, and the generator writes it
for Rust and TypeScript. A `holder` of `work` is a person's own work, one of `read` is
what a reader may be given beside it, and one of `manage` is administration.

| Permission | What it allows | Methods |
| --- | --- | --- |
| `agents.change` | Change the coding agents and their accounts. | 6 |
| `agents.read` | Read the coding agents and their accounts. | 5 |
| `artifacts.change` | Change artifacts and folders. | 17 |
| `artifacts.read` | Read artifacts and folders. | 10 |
| `docs.change` | Change docs people edit together. | 2 |
| `docs.read` | Read docs people edit together. | 6 |
| `issues.change` | Change issues. | 13 |
| `issues.read` | Read issues. | 7 |
| `machines.read` | Read the gateway, computers, cloud boxes, phones and other gateways. | 5 |
| `organization.change` | Change the organization and who is in it. | 22 |
| `organization.read` | Read the organization and who is in it. | 14 |
| `organization.visit` | Sign the statement a visitor shows to another gateway. | 1 |
| `plugins.change` | Use the MCP apps a session shows: call their tools, send their messages. | 5 |
| `plugins.read` | Read the bytes of a plugin being moved. | 1 |
| `projects.change` | Change projects. | 9 |
| `projects.read` | Read projects. | 8 |
| `records.change` | Change the plugin's own records. | 2 |
| `records.read` | Read the plugin's own records. | 2 |
| `sessions.change` | Change sessions. | 28 |
| `sessions.history` | Read the stored records, transcripts, catalog and attachments of a session. | 9 |
| `sessions.read` | Read sessions. | 19 |
| `sharing.change` | Change shares, offers and guests. | 5 |
| `sharing.read` | Read shares, offers and guests. | 6 |
| `voice.change` | Start, keep and end a voice call. | 3 |
| `voice.read` | Read what a voice call about a decision asks for. | 1 |
| `window.change` | Report what the window shows, arrange it, and change the person's bookmarks. | 7 |
| `window.read` | Read the desktop window and the person's bookmarks. | 3 |

Administration, for an active admin only:

| Permission | What it allows | Methods |
| --- | --- | --- |
| `account.manage` | Administer model keys and the vault. | 11 |
| `cloudDevices.change` | Sign a device of the Nessa Cloud account out. | 1 |
| `cloudDevices.read` | Read the devices of the Nessa Cloud account. | 1 |
| `agents.manage` | Administer the coding agents and their accounts, and read the agents and skills in their folders. | 9 |
| `cloud.manage` | Administer the Nessa Cloud connection and its webhooks. | 11 |
| `compute.manage` | Administer rented machines. | 14 |
| `copies.change` | Change cloud copies. | 2 |
| `copies.read` | Read cloud copies. | 5 |
| `issues.manage` | Administer issues. | 12 |
| `machines.manage` | Administer the gateway, computers, cloud boxes, phones and other gateways. | 51 |
| `organization.manage` | Administer the organization and who is in it. | 29 |
| `pages.publish` | Make, publish, copy and delete pages. | 9 |
| `pages.read` | Read published pages. | 8 |
| `pages.share` | Decide who can open a page. | 8 |
| `plugins.manage` | Administer installed plugins and MCP servers. | 27 |
| `sessions.manage` | Administer sessions. | 2 |
| `sharing.manage` | Administer shares, offers and guests. | 9 |
| `simulators.manage` | Use the simulators of this computer. | 9 |
| `terminals.manage` | Administer terminals. | 14 |
| `usage.manage` | Administer usage and cost limits. | 5 |
| `voice.manage` | Administer voice calls. | 3 |
| `window.manage` | Administer the desktop window. | 1 |

What the owner's phone holds is all of them, with the pairing's own first
([OPHONE-002](../desktop/owner-phone-scope.md)), and what any other paired device or a paired gateway holds is `pairedReader`: the stored records of
the sessions shared with it, and their artifacts.

A credential issued now can do what one issued before the split could, with these
differences, each of them less than before unless it says so:

- An outside app's key for checking that Nessa runs can no longer sign the statement
  a visitor shows. That is `organization.visit`, a person's own work.
- A credential with only the old reading word, a paired device's included, could list the
  people of an enterprise. That is `organization.read` now.
- A browser signed in with a code holds a person's own work, so it can list them. This is
  the one thing a holder gained. It also passes the first check of `window.show`,
  whose handler answers only an installed app.
- A webhook holds `sessions.history` and nothing else. The one reading word also covered
  artifacts, docs and records, which no webhook asks for.
- A paired device or gateway no longer passes the first check for docs, a plugin's
  records and moved bytes, and what a voice call asks. The handlers of those calls refused
  it before too.
- The owner, the window and a hosted admin hold all of administration, as before. The
  person at the gateway's own computer can now make a surface that holds only some of it:
  `nessa auth provision-surface` takes each permission by name.

Bringing back an owner who lost their credential ends the ones the owner had: those the
gateway made when it was set up or at an earlier recovery, whatever words they hold, and
any other of the owner's that may issue credentials (`organization.manage`). It reads how a
credential was made, so an owner from before a word changed is brought back too. The
new one must be able to issue credentials.

### A permission nobody knows

What a permission is called can change while a credential that holds it is still stored,
and a registry may have been written by a later Nessa. The rule for that does not name any
word. A permission is known when the policy lets some kind of holder have it by some
path. A stored credential with an unknown one is kept as it is and the word allows
nothing, because every policy that allows something names what it allows. The gateway says
once, when it opens the registry, which credentials still in use hold such a word, and
which word. A window joins the panel's credential with the words that are known, and is
refused when none is. The registry opens, so the owner can sign in with the credential
file and hand out what is missing.

A new credential with an unknown word is refused, as before. A webhook that was still
being made when the gateway stopped is such a new credential: it is refused and dropped,
and the gateway starts. A known permission in the hands of someone who may not hold it is
refused too: something else changed the registry.

A pairing says what it gave, and an owner's phone signed it. When that is not what the
credential holds, or the signature no longer fits, the device is not let in and is paired
again. The record still opens, so the owner can see the device and remove it. The gateway
decides both and tells a window which credentials to make again (`outdated` in
`credentials.list`), so no window compares words to find out. Settings says so beside a
linked device and beside a key for an outside app. A key that still holds some known
permissions is not named, since it still works for those: Settings says it was made
elsewhere or by an older Nessa.

A person of a hosted gateway who signed in there before a word changed keeps that
credential: signing in again finds it and does not make another, and there is no owner's
file on such a gateway to start from. That gateway's registry is reset, the project's rule
for old stores in alpha.

```mermaid
sequenceDiagram
    participant Gateway
    participant Registry
    participant Policy
    participant Device
    Gateway->>Registry: open
    Registry->>Policy: may this holder keep this permission?
    alt it may
        Policy-->>Registry: yes
    else no kind of holder may, by any path
        Registry-->>Gateway: kept, allows nothing, said once in the log
    else another holder may
        Registry-->>Gateway: refused: the registry was changed
    end
    Device->>Gateway: sign in with a paired key
    alt the credential holds what the pairing gave
        Gateway-->>Device: session
    else it does not, or the phone's signature does not fit
        Gateway-->>Device: not valid: pair again
    end
```

### A permission that is new

A credential lists its permissions, and the list is written when it is made. A Nessa with a
new permission would refuse its own window the methods that ask for it. So
`SignInStore::give_new_permissions` compares, once at each start with `--provision-local`,
what each of Nessa's own credentials holds with what `given_to` and `owner` say now. How a
credential was made says whether it is one of them: the bootstrap and owner recovery make the owner's,
surface provisioning the window's and `nessa mcp`'s, and a window credential follows the window
it acts as.

`chosenPermissions` in the registry names the credentials whose permissions a person listed
with `--grants` or `--chat-grants`, and every browser that signed in with a copy of such a list,
so the choice holds after the window it came from ended. `permissionUpdates` keeps, for each
addition, the credential, what was added, the time, the revision and the cause. A window that was given less before the
registry had that list, and is no admin, stays as it is: Nessa makes its own window an admin. One
that kept an admin's permission can't be told from an older one, and gets everything once.

A phone signed the permissions it was given, so it is paired again instead (AUTHZ-009). Keys
for outside apps are made again by the person.

What a stored credential may do keeps no state: each answer is a function of the credential and the policy,
so a comparison of every kind of holder, path and permission takes the place of a model.


## Expected outcomes

Each row's answer follows from a source above. None needed a decision.

| Row | Who asks what | Today | Source |
| --- | --- | --- | --- |
| A1 | A gateway holds `machines.read`, a permission of administration or one of a person's own work | refused | Peer gateways: "and nothing else" |
| A2 | A person holds `environment.serve` | refused | Peer gateways: "never `environment.serve`" |
| A3 | An admin credential issued over the product path | refused | Cedar primer: "cannot hand out an admin membership" |
| A4 | A permission of administration held on the product path | refused | Cedar primer: "or a permission of administration" |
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

- **The role conjuncts** of `work.permission` and `issue.admin`. `MembershipRole` has no third role,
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

- `crates/nessa-auth-adapters/src/cedar/policy_table_tests.rs`: `spec_authz_00N_*`
  and `every_access_policy_mutant_breaks_a_row`.
- `crates/nessa-policy-table/src/tests.rs`:
  `a_declared_equivalent_passes_only_while_it_survives`.
- `crates/nessa-auth-adapters/src/cedar/evaluator_tests.rs` holds the
  evaluator's identity and snapshot checks, and one permission against each other,
  administration included.
- `crates/nessa-auth-adapters/src/local/registry.rs`, `external_tests.rs` and
  `pairing/owner_phone_purpose_tests.rs` open registries with a word nobody ever used, and
  `crates/nessa-auth/tests/domain/pairing/disclosure.rs` checks what a pairing gave.
- `src/desktop/workspace/adapters/gateway/sharing-gateway.test.ts` holds the share targets.
- `crates/nessa-auth-adapters/src/local/registry/surfaces_tests.rs` and
  `crates/nessa-server/tests/updated_permissions.rs`: `spec_authz_010_*`. The second starts the
  real program on an older registry and checks that the window's token file stays the same.
