# Feature: The app contract for Library items, live docs and Nessa Cloud

## User intent

Saurav, 2026-12-22, on building shared apps, docs and the cloud Library with
many agents at once: "identify all the shared contracts that might block
things have those interfaces shipped the first thing". Every gateway method
those parts need is declared here first, with who may call it, so the desktop,
the gateway and the CLI are built side by side against one shape. Until an
area is built, its methods say so.

The shapes are in `protocol/product/v1.json` and `manifest.json`. This file
holds only the rules that are true of all of them. Each area's own rules go
in that area's feature file.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| CLOUDAPP-001 | A declared method whose area is not built answers the area's own typed `not_available_yet`. It reads nothing and changes nothing. | `every_unbuilt_method_answers_not_available_yet` in `crates/nessa-gateway/tests/product/socket/not_available.rs`, one row per method |
| CLOUDAPP-002 | It still refuses params that are not its declared type, as `invalid_request`. A client built against the shape is held to it before the area exists. | `an_unbuilt_method_refuses_params_it_does_not_declare` in the same file |
| CLOUDAPP-003 | `page.*`, `copies.*`, `accountKey.*` and `nessaCloud.usage` act with the gateway's one Nessa Cloud account. Only an active admin who holds `credential.manage` on this gateway may call them. Cedar decides, each area by its own action, before params are read. | `granted_rows` in `crates/nessa-auth/src/adapters/cedar/policy_table_tests.rs`, `only_an_active_admin_who_manages_credentials_uses_the_nessa_cloud_account` in `evaluator_tests.rs`, `an_unbuilt_method_is_refused_without_its_grant_before_its_params_are_read` |
| CLOUDAPP-004 | The new `artifact.*` methods, `folder.*` and `doc.*` name an artifact or folder by its own id, never by a chat. A paired device or another gateway is refused `forbidden`, as for `artifact.library`: its grants name chats, and an artifact here may have none. | `a_paired_device_cannot_reach_the_library_or_live_docs` |
| CLOUDAPP-005 | Publishing, sharing, turning copies on or off and everything about the account key are not offered as CLI commands or MCP tools. An agent publishes only through its own tool, which asks the person first. | `protocol/product/surface-exclusions.json`, `scripts/product-protocol/surface-parity.test.mjs` |
| CLOUDAPP-006 | Every list answers with a cursor for the rest, or names the cap that makes it whole. | `scripts/architecture/answer-lists.mjs`; `copies_find_takes_at_most_its_page_of_artifacts` for the one capped list |

## Plan

- No state model: nothing here holds state or waits. A request is decoded and
  refused in O(size of the frame), and a frame is at most 64 KiB. Each area
  brings its own model before it answers anything else.
- One handler file per area in `crates/nessa-gateway/src/product/`:
  `artifacts.rs`, `folders.rs`, `docs.rs`, `publish.rs`, `page_people.rs`,
  `page_builds.rs`, `copies.rs`, `account_key.rs` and `cloud_usage.rs`.
  `not_available.rs` owns the refusal they share.
- When an area is built, its thread replaces the handler, removes the method's
  row from `not_available.rs`'s test, and takes `not_available_yet` out of that
  area's error codes once no method of it answers so. `not_available.rs` and
  its test go with the last one.
- No conversation stress step yet: these methods only refuse, and none is
  reached by a conversation. The areas that change what a conversation does
  extend the suite.
