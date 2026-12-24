# Feature: What the Nessa Cloud account uses, read by the gateway

## User intent

Saurav, 2026-12-22: Settings › Accounts says how much of the plan is used. The
numbers are Nessa Cloud's. This gateway asks for them with the account that is
signed in here, and passes on what it hears. The screen's own rules are in
[Plan and usage in Accounts](../desktop/cloud-plan-and-usage.md).

A person must not see another account's numbers, or old numbers as if they were
new, and the token of this computer's sign-in must reach nobody but Nessa Cloud.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| CLOUDUSE-001 | An answer is given only when it names the account that was signed in here when Nessa Cloud was asked, and that sign-in is still the one here when the answer or the refusal arrives. It carries that account's id, so a window can tell whose numbers it got. When the sign-in changed meanwhile, the one that was asked for is gone, and it says no account is signed in. | `usage_is_answered_only_for_the_sign_in_it_was_asked_for` in `crates/nessa-gateway-cloud/tests/nessa_cloud/usage.rs` |
| CLOUDUSE-002 | Nessa Cloud is asked once per read, at the service's address in this gateway's configuration, with this computer's own token. A redirect is not followed. Nothing is kept, so no older number can be shown as new. | `usage_is_the_services_record_of_the_account_or_a_reason` in the same file |
| CLOUDUSE-003 | The answer carries Nessa Cloud's plan, limits and use unchanged. Publishing is `paused` when it is paused for this account or for everyone. | `cloud_usage_is_the_clouds_own_answer_in_the_wires_words` in `crates/nessa-gateway-cloud/tests/methods/usage.rs` |
| CLOUDUSE-004 | Without numbers it says why: the vault is locked, no account is signed in, or Nessa Cloud can't be read. An account whose sign-in brought no token, or whose token Nessa Cloud refuses, counts as not signed in, because signing in again is the way out. No answer within 15 seconds, an answer over 16 KiB, one that doesn't fit the contract and a number the app can't hold exactly all count as unreadable. | `cloud_usage_says_why_it_has_no_numbers`, `usage_is_not_asked_without_a_sign_in`, and the tests of CLOUDUSE-001 and CLOUDUSE-002 |
| CLOUDUSE-005 | Only an active admin who holds `cloud.manage` may ask, and that is decided before anything is read. | `a_cloud_or_library_method_is_refused_without_its_grant_before_its_params_are_read` in `crates/nessa-gateway/tests/product/socket/not_available.rs` |

## Plan

- No state model. A read holds nothing between calls, so there are no states to
  search. The one order that matters, the account changing while Nessa Cloud is
  asked, is CLOUDUSE-001 and its test runs every change.
- Cost: one request to Nessa Cloud and two vault reads for each call, whatever
  the account has.
- `usage/application.rs` decides, over two ports: `UsageAccounts` (who is signed
  in) and `UsageService` (Nessa Cloud). `usage/infrastructure` fills them from
  `NessaCloudConnections` and over HTTPS.
- It is a read, so `nessaCloud.usage` is also a CLI command and an MCP tool, for
  whoever the rule above admits.
- No conversation stress step: no turn changes because of it.

- Nessa Cloud answers from the account's one record,
  `GET /_api/v1/accounts/me`, so the numbers are the same that refuse a publish.

## Alternatives

- Keeping the last answer to show while Nessa Cloud can't be reached. The window
  already keeps what it has read, and a copy here could outlive a sign-out.
- Sending the sign-in's plan when usage can't be read. It is as old as the
  sign-in, so it could name a plan the account no longer has.
