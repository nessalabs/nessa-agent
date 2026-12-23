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
  generated from those two and `surface-hints.json`.
- Nothing on the wire changes. A shared refusal has its new name in code and is
  spelled as today's answers spell it, so `busy` and `unavailable` are still one
  code on the wire. Handlers spell some of them in other ways: a reused
  request id is, for example, also `invalid_request`, `idempotency_conflict`,
  `request_conflict` or `channel_request_conflict`, and a moved revision also
  `stale_change` or `mcp_servers_revision_conflict`. A request too large for one
  frame closes the socket. A handler that spells a refusal otherwise keeps
  its own code until it goes through the shared frame.
- The manifest does not list each method's own errors yet. A method
  listed in `scripts/product-protocol/method-errors.mjs` has the enum its handler
  answers from. Such an enum can name codes the method never gives, and a handler
  can still give a code outside it, such as a shared one or
  `conversations_not_configured`. A method not listed there has `UnlistedCode`. No error carries its typed details yet:
  `ErrorCode::details` answers nothing until the manifest lists each method's
  errors with them.
- Four handlers decode through `decode_params` today. The others decode by hand
  and move to it with the shared frame.
- Whether a method changes something is known for methods offered to the CLI and
  MCP (`readOnly`). Any other method counts as changing something, which is the
  safe side: a refused call is then not said to have changed nothing.
- Nineteen method names are also names of shapes (`person.invite` and
  `PersonInvite`), so the method types have a module of their own.

## Requirements

- **CONTRACT-001**: Every manifest method has exactly one Rust type with its wire name, params, answer, grant and lane as the manifest declares them.
  Required scenarios: every-method-once, one-of-several-answers
- **CONTRACT-002**: `decode_params` decodes a method's params as the type its method type names, so the two cannot differ.
  Required scenarios: every-method-decodes
- **CONTRACT-003**: A method without params takes an empty object and nothing else.
  Required scenarios: only-an-empty-object
- **CONTRACT-004**: The refusals any method may give are declared once, in the manifest. Each has a name and a meaning, and is spelled on the wire as today.
  Required scenarios: todays-spelling, a-bad-declaration-is-refused
- **CONTRACT-005**: Whether a refused call happened has two answers, `no` and `unknown`.
  Required scenarios: two-spellings
- **CONTRACT-006**: A method counts as changing something unless it is declared read-only.
  Required scenarios: only-declared-reads-change-nothing
- **CONTRACT-007**: The client has one map from every manifest method to its params and answer.
  Required scenarios: every-method-in-the-client
- **CONTRACT-008**: A method's error type is an enum of the schema or says that its errors are not listed. An entry that names no enum or covers no method stops the generator.
  Required scenarios: the-closest-entry-wins, a-stale-entry-is-refused
- **CONTRACT-009**: When the generator refuses its input, no generated file changes.
  Required scenarios: nothing-is-written
- **CONTRACT-010**: The number of methods whose errors are not listed never grows.
  Required scenarios: the-count-only-falls

## Checks

| Rule | Check |
| --- | --- |
| CONTRACT-001, 006, 007, 008, 010 | `scripts/product-protocol/method-types.test.mjs` |
| CONTRACT-001, 002 | `crates/nessa-protocol/tests/product_methods.rs` |
| CONTRACT-003, 004, 005 | `crates/nessa-product-values/tests/values.rs` |
| CONTRACT-004, 009 | `scripts/product-protocol/method-types.test.mjs`, `protocol-generation.test.mjs` |
