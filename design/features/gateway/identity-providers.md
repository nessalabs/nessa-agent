# Identity providers: one membership model, and a provider that manages people

## User intent

An organization hosts its gateway and signs its people in through the
identity provider it already has. The gateway must not care which one. It
keeps one model of a hosted person (issuer and subject, standing, name), and
exactly one source decides a person's standing: the provider's event feed,
the provider's member list, an invite list Nessa keeps, or the token alone.

An organization on AWS uses an Amazon Cognito user pool. Cognito can list its
users and lets an administrator change them, so an admin invites, removes,
restores and promotes people from Nessa, and the pool stays the only owner of
who is a member. The same product methods work for the roster and for a
managed provider, and a client learns from one answer whether to offer them.

The membership rules and their model are the MembershipSources page
(`docs/state/services/auth/auth-membership-sources.md`). The gateway role's
permissions and the pool's settings are listed there under Cognito; the
stack that provides them is `deploy/aws/cdk`.

## Requirements

- **IDP-001**: Every provider adapter keeps one contract, run through the real adapter against a fake of its provider: a member signs in, an admin is an admin, an unknown role is a member, another tenant's token is refused, a removed person's session ends within the source's bound, and a person added again is the same principal.
  Required scenarios: plain-oidc-with-an-organization-claim-conforms-as-a-token-source, plain-oidc-for-a-whole-issuer-conforms-with-a-roster, workos-conforms-as-a-feed-source, a-member-list-with-a-list-valued-role-claim-conforms-as-a-listing-source
- **IDP-002**: Under the roster a subject is a member only by an invite an admin made for their verified email and has not taken back; one invite lets one subject in once; and a roster action is refused for another source or below the leader's fence.
  Required scenarios: an-invite-lets-one-subject-in-once-with-the-invites-role-and-name, a-withdrawn-invite-lets-nobody-in, an-admin-removes-restores-and-changes-roles-with-evidence, roster-operations-are-refused-for-another-source-and-below-the-fence, the-first-admin-is-seeded-only-into-an-empty-roster
- **IDP-003**: Under a listing the registry's standing is exactly a member list the leader read twice the same. A sign-in never creates a person, an empty or unreadable list removes nobody, and a deposed leader's list is never written.
  Required scenarios: an-unchanged-list-is-read-once-and-writes-nothing, a-changed-list-is-read-twice-the-same-and-written-whole, a-member-missing-from-only-one-read-is-not-removed, a-list-that-returned-to-an-earlier-content-does-not-let-a-deposed-leader-write, an-empty-list-is-unreadable-and-removes-nobody, a-person-created-and-removed-between-polls-is-never-admitted
- **IDP-004**: A Cognito user pool is a listing. A member is an enabled user whose status is `CONFIRMED` or `EXTERNAL_PROVIDER`, known by their `sub` attribute and never by their user name; an admin is a member of the configured group; the whole pool is read across pages. The region comes from the pool id, and a gateway whose issuer is not that pool's own does not start.
  Required scenarios: cognito-conforms-as-a-listing-that-manages-people, only-enabled-confirmed-users-are-members-with-their-group-and-profile, only-an-enabled-confirmed-user-is-a-member, the-subject-is-the-sub-attribute-never-the-username, the-whole-pool-is-read-across-pages, a-user-is-read-whole-or-the-page-is-refused, cognito-takes-its-region-from-the-pool-id-and-refuses-another-issuer, the-pool-settings-reach-the-adapter-as-they-were-parsed
- **IDP-005**: A pool read that cannot be trusted is an unreadable list, never a shorter one: throttling, a failure, a wrong key, scope, pool or group, an answer past 1 MiB, or a pool past 50 pages of 60 users. One gateway makes at most 20 calls a second to the pool, counted across every caller, under Cognito's 30 list calls a second. Calls go only to `https` or to this machine, and a value never closes the quotes of a filter.
  Required scenarios: a-throttled-or-failed-read-changes-nothing, a-wrong-key-scope-pool-or-group-reads-as-unavailable, a-pool-past-the-cap-is-unavailable-and-pages-are-spaced, the-list-rate-stays-under-the-user-list-quota, every-call-from-every-caller-waits-its-turn, every-cognito-refusal-reads-as-one-kind, only-https-or-this-machine-is-called, a-filter-value-never-closes-its-quotes, the-pool-refuses-what-cognito-refuses
- **IDP-006**: The gateway calls one `HostedPeople` whatever the source. Under the roster it is the registry; under a listing whose adapter manages people every method goes to the provider and Nessa writes no standing itself; under any other source every method answers `membership_managed_by_provider`. `organization.getMembershipSource` says which with `managed`, and an invite id is `inv_<number>` or `sub_<subject>` with one parser.
  Required scenarios: only-a-listing-source-reaches-the-provider, a-person-of-another-issuer-or-nobody-is-not-found, a-principal-resolves-to-the-subject-its-row-holds, a-provider-invite-is-named-by-its-subject, invite-ids-order-numbered-first-and-refuse-odd-subjects, a-member-list-that-manages-people-conforms, a-managed-listing-sends-every-method-to-the-provider, each-provider-refusal-has-its-wire-code, provider-invites-page-by-their-subject, the-schema-carries-the-invite-id-the-registry-parses, a-composed-cognito-gateway-sends-an-admins-invite-to-the-pool, membership-says-whether-people-are-managed-here
- **IDP-007**: What an admin asked a provider to do is kept in the registry before the provider is called, with who asked and when, only under a listing and only above the leader's fence. A request that cannot be kept asks the provider nothing. The newest 1024 are kept.
  Required scenarios: what-an-admin-asked-is-kept-before-the-provider-is-called, a-request-that-cannot-be-kept-asks-the-provider-nothing, a-provider-request-is-kept-with-who-asked-and-only-under-a-listing, the-newest-provider-requests-are-kept
- **IDP-008**: Each managed action is a fixed order of Cognito calls that is safe to ask again. An invite creates the user under their email with the invitation sent by email, and adds an admin to the group; a removal disables and signs out; a restore sets the group and then enables; a role changes the group only when it differs; only a user who has never signed in is withdrawn, and an invite accepted while it is being withdrawn keeps its account; an address that already has an account is a conflict. Every refusal but unavailable means that the pool is as it was: once a first call has changed it, a later refusal of the same action is unavailable.
  Required scenarios: an-invite-creates-the-person-at-the-pool, a-half-done-invite-is-repaired-by-asking-again, a-refusal-after-the-first-change-is-unavailable, a-removal-disables-and-signs-out-and-a-restore-enables, a-role-is-the-admin-group-and-changes-only-when-it-differs, only-a-waiting-invite-is-withdrawn, an-invite-accepted-while-it-is-withdrawn-keeps-its-account, an-address-that-already-has-an-account-is-a-conflict, a-pool-that-signs-in-by-username-is-managed-the-same-way
- **IDP-009** [model]: The design of the roster and the listing holds with one leader change and a paused old leader that can still write what it read: a roster member is one an admin's word stands for, one invite makes one member, the registry under a listing is the list last written and never an older one, and no deposed write lands. A managed action is the model's `Change` step followed by a poll, so these rules cover it unchanged.
  Model rules: auth-membership-sources#RosterFollowsAdmin, auth-membership-sources#OneInviteOneMember, auth-membership-sources#RegistryIsTheList, auth-membership-sources#ListingNeverRegresses, auth-membership-sources#NoDeposedWrite

- **IDP-010**: A team that has an admin keeps one. Removing the only admin, or making them a member, is refused as `person_last_admin`, whoever asks. Under the roster the check and the change are one registry write, so two admins acting at once leave one. Under a provider that manages people the adapter reads the provider's admins and makes its removals and role changes one at a time; what someone does in the provider's own console is the provider's.
  Model rules: auth-membership-sources#RosterKeepsAnAdmin

- **IDP-011**: A person who comes in through WorkOS has the name of their WorkOS user record. AuthKit's token carries none, so a resync reads the organization's users beside its memberships and an event that makes someone active reads that user. A user WorkOS no longer has is a member without a name; any other failed user read fails the read, which is tried again.

- **IDP-013**: An email counts for the roster when the token says `email_verified` is true. Microsoft Entra sends no such claim, so from Microsoft alone, known by the issuer's host, its own `xms_edov` claim (the email's domain is verified by the tenant) counts instead when `email_verified` is absent. The same claim from any other issuer means nothing, and a token that says the email is not verified is believed.
- **IDP-012**: An admin invites people from the window (on Settings › People, or from a team's Add people dialog). Invite someone is offered only once `organization.getMembershipSource` has answered that admins manage people here; an answer that was not read is said as such, with a way to read again, and is never shown as "nobody waits". The page's invite state has one owner, a reducer with three states (at rest, drafting, sending), paired with epoch-fenced cursor pagination over `invites.list`: one press sends one request, a second press while it is out does nothing, an answer to an older request is dropped by its number, and a send comes to rest only once the list read made after it has answered or failed, so the page never shows the list from before a change as the list after it. A list that could not be read again is shown as last read and said to be so, and a failed Load more reports its failure with a retry. A refused invite keeps what was typed and says the gateway's reason, and a withdrawal names the one invite it was pressed on. The list under Invited is `invites.list` read one cursor page at a time via Load more; a list with a next cursor is not counted as whole. An invite shows its role and the days it has left; one the provider keeps shows the role alone. The gateway decides everything. The window holds back the button only by the limits the product schema publishes for `invites.create` (`personInviteFault` in the client reads them from the generated shapes, a name counted in characters and an address in bytes); it sends the address as typed, since trimming it is the gateway's, in a plain text field so the browser's own idea of an address neither changes it nor stops Enter, keeps no rule of its own about what an address or a name is, and what the schema cannot say comes back as the gateway's refusal.
  Required scenarios: the-window-offers-inviting-only-where-people-are-managed, unread-invites-are-said-not-shown-as-none, every-state-against-every-event, one-press-sends-one-invite-and-a-refusal-keeps-the-draft, a-withdrawal-names-one-invite, a-cut-short-invite-list-is-not-called-whole, an-invite-waits-with-its-role-and-days, the-gateway-read-pages-until-the-end, roster-sign-in-and-window-invites

## Plan

- [x] `model` MembershipSources with negative controls for the roster and the listing. A managed action is the model's `Change` step, so the model has no new state.
- [x] `sources` `MembershipSource`, the roster in the registry, `ListingFeed` over a `MemberList`, the provider contract.
- [x] `port` `MemberManagement`, `ManagedPeople`, the request record, one invite id for both kinds.
- [x] `wire` `organization.getMembershipSource` answers `{ source?, managed }`; an invite's `expiresAt` is optional; the generated Rust and TypeScript shapes and the client.
- [x] `cognito` `nessa-cognito-aws`: the pool as a member list and its management calls, signed by `nessa-aws`; no AWS SDK.
- [x] `fake` `FakeCognito`, which refuses what the service refuses; the provider contract through it.
- [x] `compose` The gateway parses the pool id and issuer, builds the adapter with the instance role or the AWS key settings, and hands `ManagedPeople` to the people routes.
- [x] `last-admin` The guard in the roster's one standing write, in the Cognito adapter and in the test provider; the model rule and its negative control; the wire code and the desktop's words for it; `verification/eval/enterprise/stories/hosted-roster-invites.ts`.
- [x] `workos-names` The WorkOS adapter reads user records; the conformance fake mints tokens without a name; `verification/eval/enterprise/stories/hosted-sign-in-and-refresh.ts` names a person from the user record.
- [x] `window` Invite someone and the Invited list on Settings › People (`src/desktop/teams/model/team-invites.ts`, `ui/invites-section.tsx`), checked in the roster gateway's own window by `verification/eval/enterprise/stories/hosted-roster-invites.ts`.
- [ ] `stress` A conversation stress step for a Cognito gateway. Setting loopback `AWS_ENDPOINT_URL` (without `NESSA_PUBLIC_ORIGIN`) lets `cognito` accept `<AWS_ENDPOINT_URL>/<pool id>` and run end to end against a local AWS emulator (`just aws-mock`); without `AWS_ENDPOINT_URL` the pool's real AWS issuer stays required.
- [x] `stack` The pool, its admin group, the invitation email and the gateway role's nine actions in `deploy/aws/cdk`.
- [ ] `live` A run against a real AWS Cognito user pool for what an emulator cannot prove: invitation email delivery, real Cognito throttling, and real IAM policy enforcement.

## Adversarial review

Not run yet for the managed-provider and Cognito parts. Open questions a
reviewer should start from:

- The fake encodes what the Cognito API reference says. Three things come from practice and not from the reference: that the user name of a pool that signs in by email is the email given to `AdminCreateUser`; how the `email` filter treats letter case; and what `AdminRemoveUserFromGroup` answers for a user who is not in the group (the adapter reads the group first and never asks).
- Withdrawing an invite reads the status and then deletes. A first sign-in between the two deletes a member.
- Removing the last enabled user at the provider's console leaves an empty list, which is unreadable, so standing stays as it was. Nessa's own removals no longer get there (IDP-010).
- The Cognito last-admin check reads the admin group and then changes it: two provider calls. One gateway makes them one at a time, but the provider's console and a leader that lost its lease mid-call are outside that.
- A WorkOS event page with many new people makes one user read each, up to 100 in a page.
- The request record is evidence of what was asked, written before the call. It is not evidence that the provider did it.

## Verification

- `spec_idp_001_*` and `spec_idp_006_a_member_list_that_manages_people_conforms` in `crates/nessa-auth-adapters/tests/conformance_tests.rs`.
- `spec_idp_002_*`, `spec_idp_006_a_principal_resolves_to_the_subject_its_row_holds` and `spec_idp_007_a_provider_request_is_kept_with_who_asked_and_only_under_a_listing`, `spec_idp_007_the_newest_provider_requests_are_kept` in `crates/nessa-auth-adapters/src/local/registry/roster_tests.rs`.
- `spec_idp_003_*` in `crates/nessa-auth/src/adapters/listing/tests.rs`.
- `spec_idp_006_*` and `spec_idp_007_*` for `ManagedPeople` in `crates/nessa-auth/tests/application/managed_people.rs`.
- `spec_idp_004_*`, `spec_idp_005_*` and `spec_idp_008_*` in `crates/nessa-cognito-aws/tests/cognito.rs`; `spec_idp_004_a_user_is_read_whole_or_the_page_is_refused`, `spec_idp_004_only_an_enabled_confirmed_user_is_a_member` and `spec_idp_005_every_cognito_refusal_reads_as_one_kind` in `crates/nessa-cognito-aws/src/answers.rs`; `spec_idp_005_only_https_or_this_machine_is_called` in `src/calls.rs`; `spec_idp_005_the_list_rate_stays_under_the_user_list_quota` and `spec_idp_005_a_filter_value_never_closes_its_quotes` in `src/users.rs`.
- `spec_idp_004_cognito_takes_its_region_from_the_pool_id_and_refuses_another_issuer` in `crates/nessa-gateway-host/tests/env/hosted_identity.rs`.
- `spec_idp_006_a_managed_listing_sends_every_method_to_the_provider`, `spec_idp_006_each_provider_refusal_has_its_wire_code`, `spec_idp_006_provider_invites_page_by_their_subject` and `spec_idp_006_the_schema_carries_the_invite_id_the_registry_parses` in `crates/nessa-gateway/tests/product/people.rs`.
- `spec_idp_004_the_pool_settings_reach_the_adapter_as_they_were_parsed` and `spec_idp_006_a_composed_cognito_gateway_sends_an_admins_invite_to_the_pool` in `crates/nessa-server/tests/composition/identity_membership.rs`.
- `[IDP-006|test|membership-says-whether-people-are-managed-here]` in `packages/nessa-client/src/protocol/answers-fit.test.ts`.
- `spec_idp_010_*` in `crates/nessa-auth-adapters/src/local/registry/roster_tests.rs`, `crates/nessa-auth/tests/application/managed_people.rs` and `crates/nessa-cognito-aws/tests/cognito.rs`; the roster case of the provider contract (`the_roster_keeps_its_only_admin`); the wire code in `spec_idp_006_each_provider_refusal_has_its_wire_code`; `verification/eval/enterprise/stories/hosted-roster-invites.ts`.
- `spec_idp_011_*` in `crates/nessa-auth/src/adapters/workos/tests.rs`; `spec_idp_001_workos_conforms_as_a_feed_source`, whose fake mints tokens without a name; `verification/eval/enterprise/stories/hosted-sign-in-and-refresh.ts`.
- IDP-013: `spec_idp_013_microsofts_own_word_on_an_email_counts_only_from_microsoft` in `crates/nessa-auth/src/adapters/oidc/`.
- `[IDP-012|test|*]` in `src/desktop/teams/model/team-invites.test.ts` (every state against every event), `src/desktop/teams/ui/invites-section.test.tsx` and `src/desktop/settings/adapters/teams-gateway.test.ts`; `verification/eval/enterprise/stories/hosted-roster-invites.ts`.
- IDP-009 and IDP-010: model `auth-membership-sources` with probes in `scripts/state-docs/probes/membership-sources.mjs`.
