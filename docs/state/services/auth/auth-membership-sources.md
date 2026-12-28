---
id: auth-membership-sources
title: "One membership model for every identity provider"
kind: statechart
status: reference
parent: auth
summary: "Nessa keeps one model of a hosted person: who they are (issuer and
  subject), their standing (admin, member, removed) and their name. An identity
  provider adapter maps its own shapes onto it. Who decides the standing is one
  of three sources: the provider's event feed, the provider's member list, or an
  invite list Nessa keeps itself, so any OpenID Connect provider can be invite
  only."
sources:
  - docs/state/tla/services/auth/MembershipSources.tla
  - docs/state/services/auth/auth-hosted-sign-in.md
  - docs/state/services/auth/auth-directory-feed.md
  - crates/nessa-auth/src/application/identity_verifier.rs
  - crates/nessa-auth/src/application/directory_feed.rs
  - crates/nessa-auth/src/application/hosted_people.rs
  - crates/nessa-auth/src/application/managed_people.rs
  - crates/nessa-auth/src/application/contract_tests.rs
  - crates/nessa-auth/src/domain/email.rs
  - crates/nessa-auth/src/adapters/oidc/mod.rs
  - crates/nessa-auth/src/adapters/listing/mod.rs
  - crates/nessa-auth-adapters/src/local/registry/external.rs
  - crates/nessa-auth-adapters/src/local/registry/roster.rs
  - crates/nessa-browser-sessions/src/served_origin.rs
  - crates/nessa-gateway-host/src/env/environment.rs
  - crates/nessa-gateway-host/src/env/hosted_identity.rs
  - crates/nessa-server/src/composition/identity.rs
  - crates/nessa-server/src/composition/aws.rs
  - crates/nessa-aws/src/transport.rs
  - crates/nessa-cognito-aws/src/users.rs
  - crates/nessa-cognito-aws/src/answers.rs
  - crates/nessa-cognito-aws/src/calls.rs
  - crates/nessa-cognito-aws/src/fake.rs
  - crates/nessa-gateway-people/src/people/changes.rs
  - protocol/product/v1.json
diagramLinks: {}
model:
  spec: tla/services/auth/MembershipSources.tla
  config: tla/services/auth/MembershipSources.cfg
  steps:
    AdminInvite: "Roster: an admin invites an email. Each invite is a new one."
    AdminWithdraw: "Roster: an admin withdraws the waiting invite."
    AdminRemove: "Roster: an admin removes a member, unless they are the only admin."
    AdminSetRole: "Roster: an admin changes a member's role, unless that makes the
      only admin a member."
    AdminRestore: "Roster: an admin restores a removed person by their Nessa id."
    BindRead: "Roster: a subject with no active standing signs in; the leader reads
      the invite their verified email matches."
    BindWrite: "Roster: the leader lets them in with the invite's role and uses the
      invite up, only if the invite and their standing are as it read."
    Change: "Listing: the provider changes the membership (admin, gone, admin again)."
    Issue: "Listing: the provider issues the person a token, which keeps verifying
      after they are removed."
    AdmitCreates: "(Control only) a sign-in creates a person the list never showed."
    Poll: "Listing: a process that believes it leads reads the member list and it
      differs from the one the registry holds."
    Confirm: "Listing: the serving leader reads the member list and it is the one
      the registry holds."
    WriteList: "Listing: that process writes the whole list in one registry write,
      refused below the fence or when the stored list changed since it read."
    Stop: "The leader stops; it may still hold reads it will try to write."
    Takeover: "Another process takes the lease at the next epoch."
    Claim: "The new leader opens the registry store, which raises the store's fence
      to its epoch, and only then reads and serves."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-06T14:15:23.402Z
  config: tla/services/auth/MembershipSources.cfg
  modelDigest: f664845e91c33cb9bf453207995826373a8df58074313488e3c95680a39874d4
  states: 866
  held:
    - TypeOK
    - RosterFollowsAdmin
    - OneInviteOneMember
    - RegistryIsTheList
    - ListingNeverRegresses
    - NoDeposedWrite
    - Witness
    - RosterKeepsAnAdmin
  broke: []
  unchecked: []
---
# One membership model for every identity provider

A hosted org gateway lets people sign in through an identity provider ([hosted sign-in](auth-hosted-sign-in.md)). Providers differ: WorkOS names the organization in a claim and publishes an event feed; Amazon Cognito has no organization claim, sends groups as a list and can only list its users; a plain OpenID Connect provider (Google, Okta, Entra, Keycloak) may offer nothing but tokens. Nessa must not care. This page says what Nessa's own model is, what an adapter has to map onto it, and who decides a person's standing for each kind of provider.

## Nessa's model

| Nessa fact | What it is | An adapter supplies it from |
|---|---|---|
| Person | (issuer, subject). Never an email, never a provider-specific id. The Nessa principal is derived from that pair, so one subject is always one principal. | the token's `iss` and `sub` |
| Tenancy | Does this token belong to this deployment? | either a claim that must equal the deployment's organization (`Tenancy::Claim`), or nothing, when the issuer and client are used by this deployment alone (`Tenancy::WholeIssuer`: a Cognito pool, a dedicated Okta app) |
| Role | admin or member. Anything unknown is member. | a claim that is one string or a list of strings; admin when any value equals the admin value. Read only where the source is `Token`, or to create a person the `Feed` has not written yet; every other source owns the role itself |
| Profile | first display name and verified email, both optional | `name` (then `preferred_username`); `email` only under the deployment's email rule below. A member list or a feed fact may carry the same profile |
| Scopes | what clients ask the provider for | a setting per provider preset; `openid` always. `offline_access` is asked only of providers that need it for a refresh token |
| Standing | admin, member or removed, with the evidence of each change | the membership source below |

The verifier returns an `ExternalIdentity` with these facts and nothing vendor-specific.

**Names.** A hosted person's first name comes from the invite, else from the provider's profile, and is written only while the person has no name. After that only an admin renames them ([names](auth-person-names.md), amended: the first name of a hosted person may come from the invite or the provider).

**Email rule.** An email counts only when the token says `email_verified` is true. Microsoft Entra does not send that claim. For an issuer on Microsoft's own sign-in hosts, its optional claim `xms_edov` (the email's domain is verified by the tenant) counts instead when `email_verified` is absent. Any other provider that does not send `email_verified` cannot be used with the roster. Emails are compared after trimming and ASCII lower-casing; an address with other characters must match exactly.

## Who decides standing

Exactly one source owns a person's standing on a deployment (`MembershipSource`, which replaces `RoleOwner`):

| Source | When | Add or remove a person | A sign-in by someone with no row | How fast a removal lands |
|---|---|---|---|---|
| `Feed` | the provider publishes ordered membership events (WorkOS) | at the provider | creates them from the token, guarded as today | feed poll + 1 s ([directory feed](auth-directory-feed.md)) |
| `Listing` | the provider can list current members (Cognito, any provider with a users API) | at the provider, or from Nessa when the adapter can manage people (`MemberManagement`) | never creates: it nudges the follow loop and answers "try again" | time to read the list twice + listing interval + 1 s |
| `Roster` | the provider only signs people in | in Nessa: an admin invites an email | let in only by a waiting invite for their verified email | at once: it is a registry write |
| `Token` | the provider's tokens name the organization and there is no directory | at the provider | creates them from the token | one token lifetime |

Composition refuses to start with a combination that cannot be safe:

- `Token` needs `Tenancy::Claim`. With `Tenancy::WholeIssuer` and no directory the source must be `Roster`, or anyone with an account at that issuer would be a member.
- `Roster` needs the `email` scope and an email rule.
- `Listing` with `Tenancy::WholeIssuer` makes every user of the pool a member, so the pool must not allow self sign-up. The Cognito stack turns it off.

When a deployment's source changes, people already let in keep their standing until the new owner says otherwise: a `Feed` or `Listing` reconciles everyone at its first poll (a stored cursor of another kind counts as expired), and under `Roster` an admin removes whoever should not stay.

### Roster: Nessa keeps the invite list

An admin invites an email with a role and optionally a name. Each invite is a new one with its own id, there is at most one waiting per normalised email, and it lapses after 14 days. The first sign-in whose token carries that email under the email rule uses the invite up: in one write the subject gets its row, principal, membership and credential, with the invite's role and name. From then on the person is found by (issuer, subject); their email no longer matters, and the token's role claim is never read. Every change to an invite is kept with it in the same write: issued, replaced by a newer invite for the same email, withdrawn, lapsed, or used by a subject, each with who did it and when (`invite_transitions`, the newest kept like standing changes).

Removing a member is one registry write, and their open sockets close at the next one-second re-check. A removed person comes back in one of two ways, and never by a token alone:

- an admin restores them by their Nessa person id (the same subject, so the same principal, groups and shares);
- an admin invites their email again and the same subject signs in.

A different subject that signs in with an invited email is a new person with a new principal, even when an earlier person held that address. An invite never hands one person's work to another.

**The only admin stays.** A removal, or a role change to member, of the one person whose standing is admin is refused (`HostedPeopleError::LastAdmin`, `person_last_admin`), whoever asks, the admin themselves included. The check and the write are one registry write (`change_standing`), so two admins removing each other at once leave one. A removed person and a waiting invite do not count as an admin: only someone who can sign in today does. The rule holds for what Nessa is asked to do. It does not make a deployment that has never had an admin sign in have one.

The first admin of a roster deployment is an invite the deployment's settings name (`NESSA_IDENTITY_FIRST_ADMIN`), stored at start only while the registry holds no hosted person of any standing and no invite, so a restart never invites that address a second time. The operator credential can always invite another admin.

```mermaid
stateDiagram-v2
    [*] --> Unknown
    Unknown --> Unknown: sign-in with no invite / refused
    Unknown --> Active: sign-in [verified email matches a waiting invite, unchanged since read] / new row, invite used up
    Active --> Active: admin changes the role
    Active --> Removed: admin removes / sockets close at the next re-check
    Removed --> Removed: sign-in with no invite / refused
    Removed --> Active: admin restores the person
    Removed --> Active: sign-in by the same subject [waiting invite matches] / same principal, invite used up
```

### Listing: the provider's member list

A provider that can only list its members has no event order to follow. The leader reads the whole list on the listing interval (5 s by default; the feed's 1 s poll does not apply) and reduces it to a digest. When the digest equals the one stored, nothing is written. When it differs, the leader reads the list twice more and writes only a list it read twice the same, because a list read over several pages while it changes can miss a member. The write sets listed people's role and name, removes every other hosted person, and stores the cursor `list:<digest>`; its evidence says `Listing`, with the acting admin when a managed action caused it. `ListingFeed` wraps any `MemberList` port as a `DirectoryFeed`, so the follow loop and the registry writes are the ones the event feed uses.

Two rules keep the loop the only writer of standing:

- **A sign-in never creates standing.** A person the list has not shown yet gets "try again" and a nudge to the loop. Otherwise a person created and deleted between two polls could sign in with a token that still verifies, and no later poll would remove them, because the digest never changed.
- **A new leader claims the registry before it reads or serves.** A list can return to an earlier content, so "the stored cursor is the one I read" does not stop a paused old leader's stale list. What stops it is the store: opening the shared registry raises the store's fence to the new leader's epoch (`RegistryStore::raise` in `open_shared`), and every later write names its epoch and revision. That one claim covers every source, the roster's admin writes included. The follow loop and sign-ins start only after the store is open.

If the list cannot be read when a leader starts, no hosted person is admitted until it can. An empty list is treated as unreadable: a deployment always has at least its first admin.

### Managed listing: an admin's changes go to the provider

Some providers that list their members also let an administrator change them through an API. Such an adapter implements a second port, `MemberManagement`, and an admin can then invite, remove, restore and change roles from Nessa. The provider stays the only owner of standing: Nessa asks the provider, and the answer comes back through the list like any other change.

`ManagedPeople` (nessa-auth, application) does every managed action the same way:

1. It refuses an action whose `HostedAct` does not say `Listing`.
2. It finds the provider subject of the person named, through the mapping the registry already keeps (`ProviderRequests::subject_of`). A person of another issuer, or nobody, is `NotFound`.
3. It writes down what the admin asked (`ProviderRequests::record`): the request, the admin and the time, in the registry, under the leader's fence. A deposed leader, or a registry that cannot be written, stops here and the provider is asked nothing. The registry keeps the last 1024 requests.
4. It calls the provider.
5. It nudges the follow loop, whether the call succeeded or not, because a call that failed halfway may still have changed the pool.

Nessa writes no standing in any of these steps. The person's standing changes when the loop reads the list and writes it, with the same guards as any other list.

What the record means: it is evidence of what an admin asked for, written before the call. It does not say the provider did it. Whether it happened is what the next list shows.

A managed action can stop halfway, because most are two provider calls. Each one is safe to ask again:

| Action | Provider calls, in order | If it stops halfway | Asking again |
|---|---|---|---|
| invite | find the user by email; create them (or send the invitation again when they are still invited); add to the admin group for an admin | the user is invited as a member, not yet an admin | sends the invitation again and adds them to the group. The person gets a second email. |
| withdraw an invite | find by subject, only while they have never signed in; disable; read again; delete if they still have never signed in, otherwise enable and answer a conflict | a disabled invite that was not deleted: it is not listed as waiting and nobody can accept it | inviting the same email again enables it and sends the invitation again. A user that is gone at any step counts as withdrawn. |
| remove | find by subject; disable; sign out everywhere | the user is disabled but their refresh tokens still work at the provider. Nessa already refuses them at the next list. | disables again (no change) and signs out |
| restore | find by subject; set the group for the role; enable | the group is set and the user is still disabled, so nobody is let in with the wrong role | sets the group (no change) and enables |
| set role | find by subject; read the admin group; add or remove only when it differs | nothing is half done: it is one write | reads the group first, so it never removes someone who is not in it |

**The only admin stays, as far as Nessa's own requests go.** Before a removal, or a role change to member, the adapter reads the provider's admins (for Cognito the enabled, confirmed users of the admin group) and answers `LastAdmin` when the person is one and no other is. The read and the change are separate provider calls, so the adapter makes them one at a time (`CognitoUsers::taking_admin`): two removals through this gateway cannot both pass the read. Only the leader calls the provider, so one gateway's lock is the deployment's. This is weaker than the roster's rule in two ways, both because the provider owns the list: someone working in the provider's own console can still remove every admin, and a leader that lost its lease between the read and the change is not stopped by a fence the provider does not know. An admin group that cannot be read refuses the change as unavailable.

An invite for an email that an existing member already holds, or that two users hold, is a `Conflict`. A person invited at the provider but not yet signed in is not a member: they are in no list until they set a password.

Known gaps:

- Withdrawing an invite never deletes an account. Cognito refuses a disabled user's sign-in, so the invite is disabled first and read again: a person who completed their first sign-in before the disable is found confirmed, is enabled again and the withdrawal answers a conflict; after the disable nobody can accept, so the delete removes only an invite.
- Removing every enabled user at the provider's console leaves an empty list, which is unreadable, so everyone keeps the standing they had until someone is enabled at the provider. Nessa's own removals cannot get there: the admin who asks is enabled, and the only admin is not removed.

## In the code

| Fact | Owner |
|---|---|
| Which source a deployment has | composition. It puts the one `MembershipSource` value in every sign-in's `Admission` and every admin action's `HostedAct`; the store keeps no copy and refuses a roster action whose `HostedAct` names another source (`HostedPeopleError::ManagedByProvider`). |
| Whether people can be managed from Nessa | `HostedPeople::manages(source)`. The roster's store answers yes for `Roster`; `ManagedPeople` answers yes for `Listing`. Composition hands the gateway one `HostedPeople` (`ManagedPeople` when the listing's adapter gave it a `MemberManagement`, the store otherwise), so the handler calls one thing whatever the source. |
| What an admin asked a provider to do | `ExternalState.provider_requests` in the registry, written only by `ProviderRequests::record`, only under `Listing`, and fenced like every hosted write. |
| A person's Cognito user name | the adapter. Nessa knows a person by their `sub`; the adapter finds the user with `ListUsers` and the filter `sub = "<subject>"` and uses the `Username` that answer carries. A subject, email or name that could close the filter's quotes is refused before any call. |
| "The list has not shown this person" | the store answers `Admitted::Unlisted` and writes nothing; `HostedCredentials` turns it into "try again" and calls the `ListingNudge` port composition gave it. A person the list removed is refused as inactive, like any removed person, and gets no nudge. |
| The fence | `LocalCredentialStore::open_shared` raises the shared store's fence (`RegistryStore::raise`) before the gateway reads or serves; the store refuses a deposed leader's save. Each hosted write also names its epoch, so a deposed leader that is still running is answered `Deposed` rather than an error. |
| A waiting invite | `ExternalState.invites` in the registry, written only by `HostedPeople` (`invite`, `withdraw`, `seed_first_admin`) and used up by the sign-in that binds it. The binding's evidence names the invite's email as cause and whoever invited as initiator: the admin, or the deployment for the first admin. A lapsed first-admin invite is stored again at the next start, since an empty roster has no other way in but the operator credential. |
| A member list's cursor | `ListingFeed`: `list:` and the SHA-256 of the members sorted by subject, each field length-prefixed. A list that names a subject twice is refused. A read costs one listing; a change costs two more that must agree, tried three times before the poll fails. The feed reads its own `Clock` because `DirectoryFeed::read` carries no time. |
| Who may manage hosted people | Cedar, through the `organization.manage` action every `person.*` method names in the product manifest: an active organization admin. The gateway handler (`crates/nessa-gateway-people/src/people`) checks nothing itself; it parses the request with nessa-auth's own types (`NormalizedEmail`, `InviteId`, `PersonName`, `PrincipalId`), builds the `HostedAct` from the session and the source and epoch composition gave it, and calls `HostedPeople`. |
| Ending a removed person's sessions | the socket's own re-check (`current_identity`, once a second): `people.remove` is one registry write, the next re-check reads the membership as inactive, and the socket closes with 4004 `authorization_lost`, exactly as after a feed removal. The handler closes nothing. |
| A name a list or fact carries | the person's row (`ExternalPerson.display_name`). It becomes the principal's name only at a sign-in, and only while the principal has none. |
| A WorkOS person's name | the WorkOS adapter, from the user record. AuthKit's access token carries no name and a membership carries none, so a resync lists the organization's users (`GET /user_management/users?organization_id=`) beside its memberships, and an event that makes someone active reads that one user (`GET /user_management/users/{id}`), once per user per read. The name is the first and last name joined; the email is kept only when WorkOS says it is verified. A user WorkOS no longer has (404) is a member without a name. Any other failed user read fails the whole read, which is tried again from the same cursor, so a fact is never handed on without the name it could have had; a removal in the same page waits for that retry. |

## Settings

A hosted gateway's provider is deployment configuration: the `NESSA_IDENTITY_*` settings, written by whatever deploys it (the AWS stack writes them from its own outputs). There is no in-app provider switch. What changes is that a setting names a preset, and the preset supplies the mapping, so nobody writes claim names by hand:

| `NESSA_IDENTITY_PROVIDER` | Tenancy | Role | Scopes | Source |
|---|---|---|---|---|
| `oidc` (the default) | `NESSA_IDENTITY_ORGANIZATION_CLAIM` when `NESSA_IDENTITY_ORGANIZATION` is set, else whole issuer | `NESSA_IDENTITY_ROLE_CLAIM` (string or list) | `openid profile email offline_access` | `Token` with an organization; without one `NESSA_IDENTITY_MEMBERS=roster` must be set, or the gateway refuses to start |
| `workos` | `org_id` | feed | `openid profile email offline_access` | `Feed` |
| `cognito` | whole issuer | the `cognito:groups` list | `openid profile email` | `Listing`, managed (`NESSA_IDENTITY_USER_POOL_ID`) |

`NESSA_IDENTITY_MEMBERS=roster` selects the roster for the `oidc` preset, whose provider only signs people in, with or without an organization claim. A dropped setting never changes who decides membership silently.

Every setting, as the gateway's parser (`env/hosted_identity.rs`) reads it:

| Setting | Values | Default | Read by |
|---|---|---|---|
| `NESSA_IDENTITY_ISSUER` | the exact issuer URL | none; unset means the gateway is not hosted | every preset |
| `NESSA_IDENTITY_CLIENT_ID` | the OAuth client id | required | every preset |
| `NESSA_IDENTITY_PROVIDER` | `oidc`, `workos`, `cognito` | `oidc` | |
| `NESSA_IDENTITY_ADMIN_ROLE` | the role value that means admin | `admin` | every preset (the AWS stack sets `admins`) |
| `NESSA_IDENTITY_SCOPES` | scope names separated by single spaces; `openid` is added when left out | the preset's scopes | every preset |
| `NESSA_IDENTITY_ORGANIZATION` | the provider's id of this organization | `oidc`: none (whole issuer, named by the client id); `workos`: required; `cognito`: the user pool id | every preset |
| `NESSA_IDENTITY_ORGANIZATION_CLAIM` | a claim name | `org_id` | `oidc` with an organization |
| `NESSA_IDENTITY_ROLE_CLAIM` | a claim name | `role` | `oidc` |
| `NESSA_IDENTITY_MEMBERS` | `roster` | unset: the preset's source | `oidc` |
| `NESSA_IDENTITY_FIRST_ADMIN` | one email address | required with the roster | `oidc` with the roster |
| `NESSA_IDENTITY_USER_POOL_ID` | the Cognito user pool id, `<region>_<id>` | required | `cognito` |
| `NESSA_IDENTITY_API_KEY`, `NESSA_IDENTITY_TOKEN_AUDIENCE` | the WorkOS API key and its access tokens' `aud` | required | `workos` |
| `NESSA_IDENTITY_API_URL` | the provider's API base URL: `https`, or `http` on loopback for a test provider | `workos`: `https://api.workos.com`; `cognito`: `https://cognito-idp.<region>.amazonaws.com` | `workos`, `cognito` |

The parser refuses to start, each with its own message, when:

- any identity setting is set without the issuer, the client id is missing, or the provider is not one of the three;
- `oidc` has no organization and no `NESSA_IDENTITY_MEMBERS=roster` (everyone with an account at the issuer would be a member), or names an organization claim without an organization;
- `NESSA_IDENTITY_MEMBERS` is anything but `roster`;
- the roster has no first admin, the first admin is not one email address (`NormalizedEmail::parse`), or the scopes leave out `email`; or a first admin is named without the roster;
- `workos` lacks its organization, API key or token audience; `cognito` lacks its user pool id, or its scopes ask for `offline_access`, which Cognito does not issue;
- under `cognito` the pool id is not a region, an underscore and letters or digits (at most 55 bytes), or the issuer is not exactly `https://cognito-idp.<region>.amazonaws.com/<pool id>` for that pool (or `<AWS_ENDPOINT_URL>/<pool id>` when a loopback `AWS_ENDPOINT_URL` is set without `NESSA_PUBLIC_ORIGIN`). The region the calls are signed for comes from the pool id, so the tokens and the member list can only be the same pool's;
- a preset is given a setting it does not read (a roster or claim name under `workos` or `cognito`, a pool id or API key under `oidc`), or `AWS_ENDPOINT_URL` is combined with `NESSA_PUBLIC_ORIGIN`, `NESSA_KMS_ENDPOINT`, `NESSA_EC2_ENDPOINT`, `NESSA_AWS_*` fake keys, Cognito `NESSA_IDENTITY_API_URL`, or `NESSA_BLOB_ENDPOINT` under `ec2`, so a setting that would do nothing or quietly mix endpoints is never accepted;
- the scopes are not scope names separated by single spaces.

What the parser returns (`HostedIdentity`) holds one `HostedMembership` value, and each variant carries only what its source needs: `Token` its organization claim, `Roster` its tenancy and first admin, `Feed` the WorkOS directory, `Listing` the pool. A `Token` source without an organization claim, or a roster without a first admin, cannot be written down.

Composition (`nessa-server`, `composition/identity.rs`) takes the source, tenancy and scopes from that value. For the roster it stores the first admin's invite once the registry is open at this epoch, before the gateway serves. For a listing it follows the member list every 5 s and gives sign-in a nudge that wakes the loop, but never sooner than 1 s after the last read, so a stream of sign-ins by one unlisted person cannot make the gateway call the provider in a tight loop. A listing and a feed admit nobody until their first poll finds nothing new; a roster and a token source serve at once. For `cognito` it builds one `CognitoUsers` (crate `nessa-cognito-aws`) and uses it as both the member list and the `MemberManagement`.

### Cognito

The adapter calls the Cognito user pool API directly: a signed JSON `POST` per call, with no AWS SDK. It signs with `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY` (and `AWS_SESSION_TOKEN`) when both are set, and with the instance role otherwise; one of the two key settings without the other refuses to start. These are the same settings and the same rule the KMS adapter uses (`composition/aws.rs`). When a loopback `AWS_ENDPOINT_URL` is set (only allowed without `NESSA_PUBLIC_ORIGIN`), hosted gateway AWS runtime clients (Cognito, KMS, S3, and EC2; not desktop `awsSetup.*` stack setup) derive their API endpoint from it, and Cognito expects `<AWS_ENDPOINT_URL>/<pool id>` as its issuer; non-AWS providers (`oidc`, `workos`, `boat`) are unaffected.

The gateway's role needs these actions on the user pool and nothing else: `cognito-idp:ListUsers`, `cognito-idp:ListUsersInGroup`, `cognito-idp:AdminCreateUser`, `cognito-idp:AdminAddUserToGroup`, `cognito-idp:AdminRemoveUserFromGroup`, `cognito-idp:AdminDisableUser`, `cognito-idp:AdminEnableUser`, `cognito-idp:AdminUserGlobalSignOut`, `cognito-idp:AdminDeleteUser`.

What the pool must be: self sign-up off; a group named by `NESSA_IDENTITY_ADMIN_ROLE`; email as a way to sign in, because an invite creates the user under their email address; and an invitation email configured, because the invite asks Cognito to send it.

How a user maps onto Nessa's model:

| Cognito | Nessa |
|---|---|
| the `sub` attribute | the subject. `Username` is never used as one: it can be an email or a name the pool chose. |
| enabled, and status `CONFIRMED` or `EXTERNAL_PROVIDER` | a member |
| in the admin group (`ListUsersInGroup`) | an admin |
| enabled, and status `FORCE_CHANGE_PASSWORD` | a waiting invite, not a member |
| disabled, or any other status | not a member |
| `name`, `email` | the person's name and email |

Bounds, and why each number:

| Bound | Value | Why |
|---|---|---|
| Users a page | 60 | the most `ListUsers` returns |
| Pages a read | 50 for the users, and 50 more for the admin group | so a read ends. A pool of more than 3000 users is unreadable, not cut short: a list cut short would remove real members. |
| One answer | 1 MiB, read a chunk at a time | 60 users with every attribute fit many times over |
| Time between two calls to the pool | 50 ms | one limiter in the adapter, taken before every call by every caller (the follow loop, sign-in nudges, admin actions), so one gateway makes at most 20 calls a second. Cognito allows 30 a second for `ListUsers` and `ListUsersInGroup` together, for the whole account in a region, and that quota cannot be raised. |
| Listing interval | 5 s | unchanged. A pool of 60 users costs 2 calls a read, so 0.4 calls a second; a pool of 3000 costs about 51 calls over 2.5 s of every 5 s. |
| Nudge floor | 1 s | unchanged |

A read that changed something is read twice more, back to back, so the worst second is still 20 calls. A second deployment in the same account and region shares the 30: two large pools polling at once can be throttled, and a throttled read is an unreadable list, which changes nothing and is tried again at the next interval.

An answer the adapter cannot use is an unreadable list (`AccessError::Unavailable`), never a shorter one: a status other than 200, throttling (which Cognito answers with status 400 and the type `TooManyRequestsException`, so the adapter reads the type, not the status), a body that is not the expected JSON object, a user with no `sub` or two of them, the same `sub` twice, a page token on the last allowed page. Management calls map the provider's refusals onto `HostedPeopleError`: no such user is `NotFound`; the user exists, or is in a state the call does not allow, is `Conflict`; a parameter the provider refuses is `Invalid`; everything else is `Unavailable`.

`nessa-cognito-aws` has a fake Cognito (feature `fake`) that refuses what the service refuses: a wrong signature, credential scope, date or target; a pool it does not hold; a field or value an operation does not take; a page token it did not issue for that operation and filter; a second user with the same name; a user that does not exist; and it can be told to throttle. The adapter's tests and the provider conformance suite run against it. Nothing here has run against a real AWS account yet.

The gateway's discovery document (`GET /.well-known/nessa-identity`) carries the scopes from the settings, and clients ask the provider for exactly those. A provider that issues no refresh token (Cognito without `offline_access`, or any provider whose scopes leave it out) still works: clients use the token until it expires, the gateway closes the session with `credential_expired`, and the person signs in again.

## Product methods

An organization admin manages hosted people over the product socket. Every method needs the `organization.manage` grant, so a member is answered `not_allowed`.

| Method | Params | Result | What it does |
|---|---|---|---|
| `organization.getMembershipSource` | none | `{ source?, managed }`: `source` is `feed`, `listing`, `roster` or `token`, absent on a gateway with no identity provider; `managed` says whether the other methods work here | tells a client whether to offer inviting and removing (`managed`) or to say people are managed at the identity provider |
| `invites.create` | `{ email, role, displayName? }` | `{ inviteId }` | roster: stores a new invite and replaces a waiting one for the same address. Managed listing: the provider invites the person and sends the email. |
| `invites.list` | `{ after? }` | `{ invites, next? }`, at most 32 a page, oldest first | lists waiting invites; `next` is passed back as `after` |
| `invites.revoke` | `{ inviteId }` | `{}` | takes a waiting invite back |
| `people.remove` | `{ principalId }` | `{}` | removes a person; their sessions close at the next re-check |
| `people.restore` | `{ principalId, role }` | `{}` | lets a removed person back in as the same principal |
| `people.setRole` | `{ principalId, role }` | `{}` | makes a person who is not removed an admin or a member |

`role` is `admin` or `member`. An invite is `{ inviteId, email, role, displayName?, invitedBy?, invitedAtSeconds, expiresAt? }`. `invitedBy` is absent for the first admin, whom the settings name, and for a provider's invite, because the provider does not say who made it. `expiresAt` is absent for a provider's invite: the provider decides when it lapses.

An invite id is `inv_<number>` for a roster invite and `sub_<provider subject>` for a provider's invite. `InviteId` (nessa-auth) is the one parser of both, and the protocol schema's pattern is the same rule.

Under a managed listing the same methods mean the provider's own actions: `people.remove` disables the user and signs them out at the provider, `people.restore` enables them, `people.setRole` moves them in or out of the admin group, and `invites.revoke` deletes a user who has never signed in. The person's standing in Nessa follows at the next list, usually within about a second because of the nudge.

| `HostedPeopleError` | Wire code |
|---|---|
| `ManagedByProvider` (this source takes no admin's word here), or no identity provider at all | `membership_managed_by_provider` |
| `Invalid` (the provider refused a value) | `invalid_request` |
| `NotFound` | `person_not_found` for a person, `invite_not_found` for an invite |
| `Conflict` | `person_standing_conflict` (restore of someone not removed, a role for someone removed) |
| `LastAdmin` | `person_last_admin` (removing the only admin, or making them a member) |
| `Capacity` | `person_limit_reached` |
| `Deposed`, `Unavailable` | `unavailable`; asking again may succeed. `Unavailable` is also what a provider answers when it refuses the second half of a change it began. The answer's `applied` says which: `no` for `Deposed`, `unknown` for `Unavailable`. |
| a request nessa-auth's types refuse (email, invite id, name, principal id) | `invalid_request` |

The invite list is read a page at a time because the roster keeps up to 4096 waiting invites and one answer holds 64 KiB. Roster invite ids only grow, and a provider's invite ids are ordered by their text, so a page is "the 32 lowest ids above `after`" and an invite made or withdrawn between two pages is never listed twice.

The TypeScript client offers the same methods as `client.people` (`membership`, `invite`, `invites`, `withdrawInvite`, `remove`, `restore`, `setRole`).

## Model

`MembershipSources.tla` checks the two new sources against the registry guards, with one leader change and a paused old leader that can still write what it read. In the roster scenario two subjects hold the invited email.

| Rule | Meaning |
|---|---|
| `RosterFollowsAdmin` | a subject is a member only with the role the admin last held for them (the invite that let them in, a role change or a restore) and has not taken back since; with no waiting invite nobody is let in |
| `OneInviteOneMember` | one invite lets one subject in, once |
| `RegistryIsTheList` | with a listing, the registry's standing is exactly the list it last wrote |
| `ListingNeverRegresses` | the registry never goes back to a member list older than one it was already known to agree with |
| `NoDeposedWrite` | no write from a process that no longer leads lands once the leader serves |
| `RosterKeepsAnAdmin` | no admin's removal or role change ever takes the standing of the only admin |

Negative controls (`scripts/state-docs/probes/membership-sources.mjs`): a token alone making a member lets the uninvited subject in; a binding that lands although the invite was withdrawn since it was read lets a subject in against the admin's word; an invite that is not used up lets a second subject in on the same invite; a new leader that serves before it claims lets a paused leader's write land, and lets its stale list overwrite a newer one; a sign-in that creates a person under a listing leaves a member the list does not show; an admin action that does not look for another admin removes or demotes the only one.

A managed action adds no step to the model. To the registry, an admin's change that went through the provider is the provider changing its membership: the model's `Change` step, followed by `Poll` and `WriteList`. The request record writes no standing, and it is fenced by the same store claim `NoDeposedWrite` already covers. So `RegistryIsTheList`, `ListingNeverRegresses` and `NoDeposedWrite` hold for a managed listing unchanged, and the model was not extended. `RosterKeepsAnAdmin` is checked for the roster only: under a managed listing the provider can change its admins outside Nessa, so the model could not hold it there, and the adapter's guard is covered by its tests against the fake.

The model leaves out token verification, the email comparison and invite expiry (unit tests), the event feed (its own model), the repeated list read, and the delay between a managed action at the provider and the next list. It checks a bounded abstraction, not the code.

## Provider conformance

Every adapter runs one suite (`identity_provider_contract`, feature `contract-tests`) against a fake of its provider: a member signs in; an admin is an admin; an unknown role is a member; a token for another tenant is refused; a removed person's open session ends within the source's bound; a person added again gets the same principal; a name arrives (the WorkOS fake mints tokens without a name, as AuthKit does, so its name can only come from the user record); under the roster the only admin is neither removed nor made a member; and, where the adapter manages people (`ProviderHarness::manages_people`), an invited person is not a member until they accept, then signs in with the invited role; a role change, a removal and a restore each land through the list; a withdrawn invite lets nobody in; and an adapter that does not manage people answers every method `ManagedByProvider`. Cognito runs the suite through its fake (`crates/nessa-cognito-aws/tests/cognito.rs`). A new provider is an adapter, its fake and this suite.
