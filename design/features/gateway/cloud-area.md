# Feature: The gateway's cloud area

## User intent

Saurav, 2026-12-23, on the client and server SDKs: "the goal is to maximally
cover this decrease our build times and blat raidus for any change use DDD to
properly seperate concers and build hexagoanl design and dependency inversions
and such so we can maximally test everything as well"
([issue 2634](https://github.com/nessalabs/nessa-agent/issues/2634)).

The cloud area answers everything an app asks about Nessa Cloud: who is signed
in, webhooks, published pages, copies of artifacts, the account key, and
documents that several people edit at once.
[One way into the gateway](gateway-call.md) owns how a request reaches an area,
and [Work for a connection](connection-work.md) how an area tells a window
something. What each group does is on its own page:
[pages](page-publishing.md), [builders](page-builders.md),
[copies](cloud-copies.md), [account key](account-key-connection.md),
[webhooks](nessa-cloud-webhooks.md), [documents](live-docs.md) and
[usage](nessa-cloud-usage.md).

## Requirements

- **CLOUDAREA-001** [model]: A call uses the account that is signed in only when it is the account of the person who asked. Cedar decides, with the grant the method is listed with. A sign-in under way has an account key to change, so its address is shown to whoever may do that for the account.
  Model rules: gateway-cloud-area#OnlyTheirOwn
- **CLOUDAREA-002** [model]: A call belongs to the sign-in it began with. When that sign-in ends or the vault locks, it asks Nessa Cloud for nothing more and shows nothing it read.
  Model rules: gateway-cloud-area#NothingAfterItsEnd
- **CLOUDAREA-003** [model]: An answer says that nothing changed only when nothing did and nothing will. When Nessa Cloud was asked and no certain answer came, or a step after the change failed, it says that the change may have happened. It speaks of this try. A client that sent the request before treats every refusal as unknown ([calls](../client/calls.md)).
  Model rules: gateway-cloud-area#NoIsTrue, gateway-cloud-area#DoneIsTrue
- **CLOUDAREA-004** [model]: Each time the vault opens, by being set up, unlocked or recovered, the area gets the vault's codes and looks at the account soon. The codes stop working when the vault locks.
  Model rules: gateway-cloud-area#ReadyOnceOpen, gateway-cloud-area#NothingAfterItsEnd
- **CLOUDAREA-005**: Each refusal has one code from its method's list, or one of the codes all methods share. A method never answers with a code it does not list.
  Required scenarios: each-group, params-outside-the-contract
- **CLOUDAREA-006**: Whoever began a sign-in is the only one who sees its address, also when somebody else asks for the status meanwhile.
  Required scenarios: the-one-who-began, somebody-else
- **CLOUDAREA-007**: A gateway without webhooks, live documents or an artifact store says so for each method that needs them, and answers the rest.
  Required scenarios: without-webhooks, without-live-documents, without-a-store
- **CLOUDAREA-008**: The comments on an artifact read the same from this computer and from a copy of it. One function writes both.
  Required scenarios: the-copy-has-every-comment

## Plan

Each group has a struct that holds its ports, such as `PagesArea`. The groups are `methods/account.rs`,
`webhooks.rs`, `pages/`, `copies/` and `account_key/`, beside `docs/`. A group turns a request into
one call on what does the work, and each end of it into one refusal. A method
costs one permission check for each request and nothing for each other
method.

What does the work is not here: `nessa-publish`, `nessa-builders`,
`nessa-copies`, `nessa-account-key` and `nessa-docs` own it, and
`nessa-cloud-client` owns the calls to Nessa Cloud. `nessa_cloud/` and
`live_docs/` answer the ports of those crates from the sign-in and the
artifact store.

When a refusal may say that nothing happened:

| Group | Certain | Everything else on a change |
|---|---|---|
| All | Refused before the owner was asked | Follows the group |
| Account | The sign-in could not listen for its answer | May have happened |
| Webhooks | Not a webhook, not found, too many, paused | May have happened |
| Pages, builders | Nothing: one publish makes a page, a release and a switch, so a refusal of the last says nothing of the first | May have happened |
| Copies | Not found, not copied, request used already | May have happened |
| Account key | Refused for what was asked | No answer, a failed record, a failed store |
| Documents | Refused before the document was asked | Unavailable, ended, saved without a version |

The gateway does not name this crate. `nessa-server` hands it the area's routes,
what the area does for a connection, and a listener for the vault's openings.
The vault is not the area's. It tells the port
`OnVaultOpened` once for each opening.

The state machine is
[Answer a call about Nessa Cloud](../../../docs/state/services/gateway/cloud-area.md).

## Verification

Tests named without a path are in `crates/nessa-gateway-cloud/tests/methods/`.

- CLOUDAREA-001: `spec_copy_025_another_admin_of_the_gateway_reads_and_changes_nothing`,
  `an_account_that_cannot_be_used_is_told_apart`, and with the real policy
  `a_cloud_or_library_method_is_refused_without_its_grant_before_its_params_are_read`
  in `crates/nessa-gateway/tests/product/socket/not_available.rs`.
- CLOUDAREA-002: `spec_keyrun_001_signing_out_ends_what_the_methods_answer_for`,
  `spec_keyrun_013_leaving_at_any_step_of_a_change_ends_it_on_record`,
  `spec_copy_026_leaving_at_any_step_of_sending_a_copy_sends_nothing_more`,
  `spec_copy_025_what_is_read_while_somebody_signs_in_is_not_answered` and
  `spec_pagebuild_024_every_part_uses_the_sign_in_that_was_opened`.
- CLOUDAREA-003: `a_page_change_that_reached_its_owner_may_have_happened`,
  `spec_cloudui_015_a_limit_reaches_the_app_and_an_agent_as_the_service_said_it`,
  where the page was made and its release refused,
  `a_change_of_copies_is_surely_undone_only_when_it_was_refused_for_what_it_asked`,
  `a_key_change_that_may_have_reached_the_cloud_is_not_called_undone` and
  `a_hook_that_could_not_be_saved_may_have_been_made` and
  `a_hook_whose_address_cannot_be_used_was_made_all_the_same`.
- CLOUDAREA-004: `whoever_reads_the_vault_is_told_each_time_it_opens_and_only_then` in
  `crates/nessa-gateway/tests/product/socket/vault.rs`, and
  `spec_copy_021_an_opened_vault_starts_the_copies_that_wait_for_it`.
- CLOUDAREA-005: `Front` in `front.rs`, which every test goes through, fails on a
  code that the method does not list. `each_of_the_67_methods_refuses_a_param_it_does_not_name`,
  `a_page_whose_artifact_is_gone_is_not_opened_to_more_people`,
  `spec_keyrun_005_each_refusal_has_its_own_code`,
  `spec_copy_020_each_refusal_has_its_own_code` and
  `spec_copy_020_params_outside_the_contract_are_refused`.
- CLOUDAREA-006: `only_the_person_who_began_a_sign_in_sees_its_address`.
- CLOUDAREA-007: `a_gateway_without_webhooks_says_so`,
  `a_gateway_without_live_documents_says_so` and
  `spec_pagebuild_022_a_gateway_without_a_store_says_so`.
- CLOUDAREA-008: `spec_copy_017_every_comment_and_reply_is_in_the_copy`.
- Through a real gateway: `verification/eval/desktop/stories/`
  `nessa-cloud-sign-in.ts`, `nessa-cloud-webhooks.ts`, `nessa-cloud-usage.ts`,
  `account-key-gateway.ts`, `publish-page-privately.ts`,
  `publish-ends-with-the-sign-in.ts`, `another-admins-cloud.ts` and
  `live-doc-window.ts`, and `verification/eval/turns/stories/cloud-copies.ts`.
