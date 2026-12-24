# Feature: The app contract for Library items, live docs and Nessa Cloud

## User intent

Saurav, 2026-12-22, on building shared apps, docs and the cloud Library with
many agents at once: "identify all the shared contracts that might block
things have those interfaces shipped the first thing". Every gateway method
those parts need is declared here first, with who may call it, so the desktop,
the gateway and the CLI are built side by side against one shape.

The shapes are in `protocol/product/v1.json` and `manifest.json`. This file
holds only the rules that are true of all of them. Each area's own rules go
in that area's feature file.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| CLOUDAPP-003 | `pages.*`, `copies.*`, `accountKey.*` and `cloud.getUsage` act with the gateway's one Nessa Cloud account. Only an active admin who holds the area's permission on this gateway may call them. Cedar decides, each area by its own action, before params are read. | `granted_rows` in `crates/nessa-auth/src/adapters/cedar/policy_table_tests.rs`, `spec_authz_007_each_administration_permission_admits_only_an_active_admin_who_holds_it` in `evaluator_tests.rs`, `a_cloud_or_library_method_is_refused_without_its_grant_before_its_params_are_read` in `crates/nessa-gateway/tests/product/socket/not_available.rs` |
| CLOUDAPP-004 | The new `artifacts.*` methods, `folders.*` and `docs.*` name an artifact or folder by its own id, never by a chat. A paired device or another gateway is refused `not_allowed`, as for `artifacts.list`: its grants name chats, and an artifact here may have none. | `a_paired_device_cannot_arrange_the_library` in the same file |
| CLOUDAPP-005 | Publishing, sharing, turning copies on or off, reading another computer's copies and everything about the account key are not offered as CLI commands or MCP tools. An agent publishes only through its own tool, which asks the person first. | `protocol/product/surface-exclusions.json`, `scripts/product-protocol/surface-parity.test.mjs` |
| CLOUDAPP-006 | Every list answers with a cursor for the rest, or names the cap that makes it whole. A paged answer names `x-pageBytes`, and a page ends early rather than pass it, so it always fits a frame. | `scripts/architecture/answer-lists.mjs`; `copies_find_takes_at_most_its_page_of_artifacts` for the one capped list |

## Plan

- No state model: nothing here holds state or waits. A request is decoded and
  refused in O(size of the frame), and a frame is at most 64 KiB. Each area
  brings its own model before it answers anything else.
- `pages.*`, `copies.*`, `accountKey.*`, `docs.*` and `cloud.*` are answered by
  [the cloud area](cloud-area.md), `artifacts.*` and `folders.*` by
  [the work area](work-area.md).

## What each area settles

- **Existing artifact methods (R1).** `artifacts.get`, `versions`, `comments`,
  `opened` and the comment writes name the artifact, and the chat only when it
  was reached through one. `artifacts.read` takes a chat or an artifact.
  `artifacts.addVersion` still needs the chat whose agent may be writing.
  `artifact.unpublish` is gone: `artifacts.delete` deletes everywhere, and
  `artifacts.unlinkSession` takes it out of one chat. `sessions.delete` takes the
  choice to delete its artifacts. G6 adds `place` to the rows, a rename and a
  move to what `artifacts.follow` tells, following an artifact in no chat, and an upload
  without a chat.
- **Bringing a page here (G8).** `pages.copy` and `pages.createArtifact` are admitted as
  `pages.publish` and also make an artifact, so their handler asks Cedar
  `artifacts.change` too.
- **A private page's name (G1, G8).** Nessa's servers never learn it. The page
  has a random address, and the gateway adds the title after `#` in
  `PageSummary.url`. G8's `pages.copy` drops everything from `#` on before the
  link is sent, logged or recorded, and G1 leaves the title out of everything
  it sends for a private page. Each brings a rule and a test for its half.
- **Change numbers and order.** They answer two questions and are two numbers.
  `change` is Nessa pages' own count, kept apart for a page, its live settings
  and each person, and is only sent back to refuse a stale change. `seen` is
  this gateway's count for a page and orders its answers in a window, whichever
  part changed. G1 mints it, for the page's settings, draft and server unlock
  alike. People on a page's list are ordered by their own `change`.
- **The recovery code (G2).** The vault owns it, when it was made and whether an
  older one still works. `accountKey.*` never answers one.
- **Live doc capacity (G5).** `docs.change`, `docs.setPresence`, `docs.saveVersion` and
  `docs.leave` wait in the ordinary request lane, so people typing never use the
  room kept for Stop and permission answers. `docs.join` and `docs.getPart` wait with
  the artifact reads. G5 gives live docs a lane of their own if its load check
  needs one.
- **Words.** "Account key" here is the key to what a person keeps private in
  Nessa Cloud. It is not a gateway's own key or a model provider's key.
