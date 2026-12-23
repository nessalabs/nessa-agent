# One typed definition for every gateway method

## User intent

Saurav, 2026-12-23, on the client and server SDKs: "build this safely the goal
is to maximally cover this decrease our build times and blat raidus for any
change use DDD to properly seperate concers and build hexagoanl design and
dependency inversions and such so we can maximally test everything". It is part
of [#2634](https://github.com/nessalabs/nessa-agent/issues/2634).

Someone who writes or calls a gateway method should have its name, what it
takes, what it answers and how it can refuse in one typed place, on both sides
of the wire, and the compiler should tell them when they disagree.

## Observations and assumptions

- `protocol/product/manifest.json` is the only list of methods and
  `protocol/product/v1.json` the only owner of their shapes. Everything here is
  generated from those two, `method-facts.json` and `names.json`.
- One field is new on the wire: `applied` on a refusal. Codes keep their
  spelling. A shared refusal has its new name in code and is still spelled as today's answers spell it, so `busy` and `unavailable` are still one
  code on the wire. Handlers spell some of them in other ways: a reused
  request id is, for example, also `invalid_request`, `idempotency_conflict`,
  `request_conflict` or `channel_request_conflict`, and a moved revision also
  `stale_change` or `mcp_servers_revision_conflict`. A request too large for one
  frame closes the socket. A handler that spells a refusal otherwise keeps
  its own code until it goes through the shared frame.
- The details of a moved revision are the schema's `GroupRevisionConflictDetails`,
  which says the same as those of budgets, connectors, model accounts and
  profiles. `agentAccount.*` answers `revision_conflict` without the revision
  today, because its registry does not pass it on. Its handler keeps that until
  the registry does.
- Only the shapes named in `errorDetails` have `Debug` and `Clone` among the
  generated payloads, because other payloads hold one-time credentials. Do not
  name a shape with a secret there; review checks this, not a test.
- A method's `errors` in `method-facts.json` are the codes it adds to the shared
  refusals, found by reading its handler and the use case behind it. That a
  method gives exactly these is checked by the compiler only once its handler
  answers with the type. The group,
  person, owner, enterprise and organization rule methods have theirs, and so do
  `directory.search`, `directory.teams`, `org.keys`, `org.attest*`, `share.offer*`,
  `org.link*`, `org.unlink`, `org.gatewayProof`, `guest.key`, `guest.dial`,
  `guest.hangUp`, `credential.*`, `browser.loginCode`, the rest of `share.*`,
  `directory.share`, `directory.revoke`, `directory.grants`, `conversation.share`,
  `conversation.unshare`, `conversation.shares`, `guest.refresh`, `owner.transfer`,
  `visitor.statement`, `profile.*`, `connector.*` and `githubApp.*`. A method without that list has the enum
  that `scripts/product-protocol/method-errors.mjs` names for its handler, or
  `UnlistedCode`. Such an enum can name codes the method never gives, and a
  handler can still give a code outside it, such as a shared one or
  `conversations_not_configured`. A method whose codes are in several enums must
  have the list.
- The one way in decodes params as the method's type. Handlers that have not moved
  behind it decode by hand.
- What a method changes and what a repeat does is in
  `protocol/product/method-facts.json`, one row for each method. The rows move
  into the manifest once the main branch is merged into this build.
- "Changes something" means something that outlives the connection. Following and
  its end change nothing in that sense. A read may carry on work that was asked
  for before, as reading the account key's state does while a device is joining.
- A change is `remembered` only when a test of that same method repeats it
  unchanged and with other params. Creating a session, renaming one,
  linking, adding a version, leaving one artifact out of the copies, the account
  key, and page changes other than publishing are `once` for now. The account
  key's owner keeps request ids in memory only, so a repeat after a restart would
  run again.
- An ending is safe only when its id is never used again. Uninstalling a plugin,
  deleting a box, removing a remote gateway, a helper note and a permission rule
  are `once`: their ids come back or carry a newer decision. So is a change
  guarded by a digest, because old content brings an old digest back.
- Owners keep what they answered for a while, not for ever: artifacts and folders
  the last 4096 requests, copies 30 days. A repeat comes soon after the first
  send, never days later.
- Nineteen method names are also names of shapes (`person.invite` and
  `PersonInvite`), so the method types have a module of their own.

## Requirements

- **CONTRACT-001**: Every manifest method has exactly one Rust type with its wire name, params, answer, grant and lane as the manifest declares them.
  Required scenarios: every-method-once, one-of-several-answers
- **CONTRACT-002**: The gateway decodes a method's params as the type its method type names, so the two cannot differ.
  Required scenarios: every-method-decodes
- **CONTRACT-003**: A method without params takes an empty object and nothing else.
  Required scenarios: only-an-empty-object
- **CONTRACT-004**: The refusals any method may give are declared once, in the manifest. Each has a name and a meaning, and is spelled on the wire as today.
  Required scenarios: todays-spelling, a-bad-declaration-is-refused
- **CONTRACT-005**: Whether a refused call happened has two answers, `no` and `unknown`.
  Required scenarios: two-spellings
- **CONTRACT-006**: Each method says whether it changes something, and one offered as read-only does not.
  Required scenarios: reads-change-nothing, as-the-table-says
- **CONTRACT-007**: The client has one map from every manifest method to its params and answer.
  Required scenarios: every-method-in-the-client
- **CONTRACT-008**: A method that does not list its errors has an enum of the schema as its error type, or one that says they are not listed. An entry that names no enum or covers no method stops the generator.
  Required scenarios: the-closest-entry-wins, a-stale-entry-is-refused
- **CONTRACT-009**: When the generator refuses its input, no generated file changes.
  Required scenarios: nothing-is-written
- **CONTRACT-010**: The number of methods that do not list their own errors never grows, nor does the number whose error type is `UnlistedCode`.
  Required scenarios: the-count-only-falls, no-enum-is-lost
- **CONTRACT-011**: Each method has one row saying whether it changes something and what a repeat does. A method without a row stops the generator.
  Required scenarios: every-method-has-a-row, unknown-words
- **CONTRACT-012**: A change is safe to repeat only when it needs the revision the caller read, a number that only grows, or ends one thing by an id that is never used again.
  Required scenarios: safe-for-a-reason
- **CONTRACT-013**: A change whose first answer is remembered names the tests that repeat it.
  Required scenarios: remembered-is-proven
- **CONTRACT-014**: The number of changes that take no request id never grows.
  Required scenarios: the-count-only-falls
- **CONTRACT-015**: At run time the client knows this for each method. One it does not find changes something, may happen twice and takes no request id.
  Required scenarios: missing-means-careful
- **CONTRACT-016**: The request id of a change is given with the call, not among its params. An id that names an earlier request, such as the capture a webhook reset takes, stays a param.
  Required scenarios: only-a-changes-own-id
- **CONTRACT-017**: A refusal because the revision moved says the revision there is now, in its type.
  Required scenarios: a-moved-revision-says-the-new-one, details-are-declared
- **CONTRACT-018**: A method that lists its errors has a type with exactly those codes, on both sides. A shared refusal, or a code outside its handler's enums, is not accepted there. When every method of an enum has its list, each code of the enum is on one of them. Codes that several methods meet for one reason, such as opening a chat, are written once as a group that each of them lists.
  Required scenarios: only-its-own-codes, codes-in-a-group, both-sides-have-the-codes, no-codes-of-its-own, every-code-is-given, two-codes-one-name
- **CONTRACT-019**: Every refusal on the wire says `applied`: `no` when nothing happened, `unknown` when it may have. One that nobody says it of is `unknown`.
  Required scenarios: a-refusal-says-whether-it-may-have-happened, the-schema-spells-the-same-two-answers
- **CONTRACT-020**: What a refusal says follows [GWCALL-002](gateway-call.md): `no` when the method changes nothing, when its handler was not reached, or when the handler knows; `unknown` otherwise. It holds the same for a person, for an installed app, for a visitor and for the bridge to a person's own gateway. A call made before signing in did nothing; a refused sign-in is `unknown`.
  Required scenarios: a-change-that-reached-its-handler-may-have-happened, a-handler-that-cannot-tell-leaves-a-change-unknown, an-app-is-told-whether-a-refused-call-may-have-happened, a-call-before-sign-in-did-nothing-and-a-refused-sign-in-may-have, the-window-cannot-send-session-or-guest-methods-or-the-bridge-ids, reads-answered-outside-the-router-change-nothing, a-method-that-is-not-built-yet-did-nothing, a-visitor-is-told-whether-a-refused-call-may-have-happened
- **CONTRACT-021**: What a method's own refusal says beside its code is named once, in `errorDetails` of `method-facts.json`, as a shape of the schema, and every method that gives that code says it, in its type. A code that two error enums hold may say another thing in each: its entry then names the enum. Where the refusal cannot always say it, the type holds an option. The shape holds no other shape.
  Required scenarios: what-a-code-says-is-in-its-type, details-may-be-missing, one-code-of-two-enums, details-are-flat, details-of-a-code-nobody-gives-are-refused
- **CONTRACT-022**: How long the gateway may work on a call is said once for each method, in `method-facts.json`, and a method that says nothing has the ordinary time. The gateway's one way in stops waiting then, and every client that reads the table waits that long and the travel time, so an answer the gateway still gives is not missed. A limit that somebody else owns, such as a chat's deletion, is named there and not written again. A call's params may decide it. A method whose work is stopped at the limit must say one.
  Required scenarios: a-limit-with-an-owner-is-named, only-a-real-limit, both-sides-have-the-limits, the-params-decide, the-way-in-waits-for-the-methods-own-limit, a-client-waits-longer-than-the-gateway-works, nessa-call-waits-as-long-as-the-method-says
- **CONTRACT-023**: Every shape, method, event and bound of the contract is in one crate. It is its area's when one area uses it, and the shared one when two do or the connection does. `areas.json` places only what use does not decide, and a line that is not needed is refused. No area's crate names another, so a new method changes the generated files of its own area only.
  Required scenarios: one-area-or-shared, unused-shape-has-a-place, no-second-place, every-limit-has-a-place, areas-stay-apart, connection-events-are-shared, a-method-changes-its-own-area-only
- **CONTRACT-024**: The shapes of a sign-in, a grant and a credential are the schema's in Rust too, and one translation each takes them to and from the types the auth crate decides with, so nothing is lost on the way.
  Required scenarios: a-credential-crosses-unchanged
- **CONTRACT-025**: Every method names the shape it answers with. One that has nothing to say answers with `EmptyResult`, an empty object. The generator refuses a method without a shape, and the client checks each answer against it.
  Required scenarios: a-method-without-an-answer, a-method-this-build-does-not-know
- **CONTRACT-026**: A method that may say one more thing beside any of its reasons, such as that the chosen model was not taken, names that shape once, as `anyErrorDetails` in its row. Its error type holds it as an option, and it goes before what the reason says itself. It may stand beside a refusal every method shares too.
  Required scenarios: details-beside-any-reason, beside-listed-errors-only

## Checks

| Rule | Check |
| --- | --- |
| CONTRACT-026 | `crates/nessa-product-values/tests/values.rs`, `scripts/product-protocol/method-facts.test.mjs` |
| CONTRACT-006, 010 to 018, 021 | `scripts/product-protocol/method-facts.test.mjs` |
| CONTRACT-001, 006, 007, 008, 010 | `scripts/product-protocol/method-types.test.mjs` |
| CONTRACT-001, 002 | `crates/nessa-gateway/tests/product/method_list.rs` |
| CONTRACT-025 | `scripts/product-protocol/protocol-generation.test.mjs`, `packages/nessa-client/src/protocol/product-shape.test.ts` |
| CONTRACT-023 | `scripts/product-protocol/areas.test.mjs`, `scripts/architecture/crate-layers.json` |
| CONTRACT-024 | `crates/nessa-gateway-people/tests/credentials/shapes.rs`, `crates/nessa-gateway/tests/product/credential_shapes.rs` |
| CONTRACT-022 | `scripts/product-protocol/time-limits.test.mjs`, `crates/nessa-product-values/tests/values.rs`, `crates/nessa-gateway-frame/tests/way_in.rs`, `crates/nessa-gateway/tests/cli/surface.rs`, `packages/nessa-client/src/domain/method-waits.test.ts` |
| CONTRACT-019 | `crates/nessa-protocol/src/protocol/frames.rs` |
| CONTRACT-020 | `crates/nessa-gateway/src/product/refusals.rs`, `socket.rs`, `not_available.rs`, `tests/product/socket/installed_apps.rs`, `tests/product/socket/session_journal.rs`, `tests/product/socket/writer.rs`, `tests/product/socket/subscriptions.rs`, `subscriptions/close.rs`, `subscriptions/binding.rs`, `src/product/guest_bridge_route_tests.rs` |
| CONTRACT-003, 004, 005, 017 | `crates/nessa-product-values/tests/values.rs` |
| CONTRACT-004, 009 | `scripts/product-protocol/method-types.test.mjs`, `protocol-generation.test.mjs` |
