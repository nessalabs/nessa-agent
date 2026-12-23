# Feature: One way into the gateway

## User intent

Saurav, 2026-12-23, on the client and server SDKs: "the goal is to maximally
cover this decrease our build times and blat raidus for any change use DDD to
properly seperate concers and build hexagoanl design and dependency inversions
and such so we can maximally test everything as well".

Every gateway method is matched in one function of one 11,784-line file today,
and each handler reads its params, refuses and limits its answer by hand. A
caller can't tell from an error whether the work happened. After this, a method
is a typed function of a caller and its params. Everything around it is done
once, in one place, and tested there without a socket.

The [state page](../../../docs/state/services/gateway/gateway-call.md) owns the
life of a request and its TLA+ model. How a session outage is answered is
NDEV-062 in [Nessa Cloud devices](nessa-cloud-devices.md).

## Requirements

- **GWCALL-001** [model]: In every order of answers, deadlines, disconnects and sign-outs, "nothing happened" is said only when it is true and stays true, and a method that changes nothing never says that it might have.
  Model rules: gateway-call#NoMeansNothingHappened, gateway-call#ReadsAreNeverUnknown
- **GWCALL-002** [provable]: For every way a request can end, the answer says that nothing happened only when the handler never started, said so itself, or can't change anything. Every other failed end says that it is unknown.
  Proof: `proof_gwcall_002`
- **GWCALL-003**: A request is refused before its handler starts when its lane is full, its session ended, Cedar denies it, its method isn't set up here, or its params can't be read. They are asked in that order, and the refusal says that nothing happened. A gate that breaks refuses too.
  Required scenarios: lane-full, session-ended, denied, bad-params, not-set-up
- **GWCALL-004** [model]: A handler starts only on a yes that Cedar gave to this request, for the session as it stood then.
  Model rules: gateway-call#EntersOnlyWhenAllowed
- **GWCALL-005**: A handler gets a caller only the way in can make: who asks, in which organization, with which credential, and what they were admitted as. Nothing in the params changes it.
  Required scenarios: facts-from-the-session
- **GWCALL-006**: A handler that breaks is answered instead of closing the connection. For a method that changes something the answer is unknown.
  Required scenarios: change-panics, read-panics
- **GWCALL-007**: A handler that is still working at its deadline is answered, and its work goes on.
  Required scenarios: change-times-out, late-end-says-nothing-more
- **GWCALL-008** [model]: A lane bounds the work that runs. Work keeps its place after its caller is answered or gone, and every place comes back.
  Model rules: gateway-call#RunningWorkHoldsItsPlace, gateway-call#PlacesComeBack, gateway-call#LaneIsBounded
- **GWCALL-009**: The code holds the place as long as the model does.
  Required scenarios: after-the-deadline, after-the-caller-left, after-a-panic
- **GWCALL-010** [model]: A request ends once, with one answer and one record, the record says what the answer said, and an app's call ends with its answer and with its caller.
  Model rules: gateway-call#OneEnd, gateway-call#RecordIsTheAnswer, gateway-call#AppWorkStops
- **GWCALL-011**: Every end is recorded once with the method, the caller, the request's id, how it ended, whether it happened and how long it took. That holds for refusals, for work that ends after its answer, and for a caller that left.
  Required scenarios: refused, answered, late, caller-left, app-call-stopped
- **GWCALL-012**: An answer that doesn't fit the wire is refused as too large. For a method that changed something, it is unknown.
  Required scenarios: read-too-large, change-too-large
- **GWCALL-013**: Every method the manifest declares is answered in exactly one place: by an area through the way in, or by the older function.
  Required scenarios: every-method

## Plan

- `crates/nessa-gateway-frame-core`: how a request ended, and what its answer
  may say. Pure, with no dependencies.
- `crates/nessa-gateway-frame`: `Caller`, `Handle`, `Refused`, `Routes`, the
  lanes and the pipeline. It owns three ports in its own words: `Gate` (one
  question per request: the session as it stands and Cedar's answer), `Wire` (turn an answer or refusal
  into a message, and say when it doesn't fit) and `Ends` (the record of how a
  request ended). The gateway implements them over what it has today. Nothing
  about sessions or Cedar is rewritten.
- One request is O(size of its frame and its answer). Finding its handler is one
  map lookup.
- Each handler runs in its own task. That is what lets a panic be answered and
  work outlive its answer. A method in the app-call lane is stopped when its
  caller goes, as today, and at its deadline. Its area must name that deadline,
  since a person may take minutes to review such a call.
- The deadline is two minutes unless the area names another for a method. The
  client stops waiting after 30 seconds for an ordinary request, so this bounds
  a stuck handler. A method that takes longer by design names its own.
- A handler that can't tell whether its change happened says so, with its own
  error or a shared one.
- A request without its `requestId` is refused when its params are read, since
  the contract makes it a required field. Which methods have it is the contract's
  (issue 2634, piece C). The size of an incoming frame stays with the socket,
  which refuses it before there is a request to admit.
- The record-read lane stays with the socket. Its replies hold a socket slot, are
  timed from the moment the frame arrived and have a size of their own, which the
  way in doesn't have yet. `Routes` refuses such a method.
- `group.*` moves first and is the example to copy. Until the last area has
  moved, other methods go to the older function in `socket.rs`.
- Whether something happened reaches the client as `applied` on the refusal
  ([CONTRACT-019](method-contract.md)). `product/refusals.rs` is the one place
  that turns this rule's answer into that word.

## What changes for a person

- A handler that breaks used to close the whole connection without an answer.
  Now that one request is refused and the connection stays.
- A group method that takes more than two minutes is now refused as unknown. It
  used to stay unanswered for as long as it ran.
- A gateway without groups refuses a group method as `unknown_method` instead of
  `group_store_unavailable`.
- A group list too large to send is refused as `response_too_large`. It used to
  close the connection.
- Everything else answers as before, with the same codes.

## Adversarial review

See the pull request until the first review is done.
