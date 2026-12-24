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
  Required scenarios: the-wire-says-whether-it-happened
  Proof: `proof_gwcall_002`
- **GWCALL-003**: A request is refused before its handler starts when its lane is full, its session ended, Cedar denies it, its method isn't set up here, or its params can't be read. They are asked in that order, and the refusal says that nothing happened. A gate that breaks refuses too.
  Required scenarios: lane-full, session-ended, a-role-taken-away-after-signing-in, denied, bad-params, not-set-up
- **GWCALL-004** [model]: A handler starts only on a yes that Cedar gave to this request, for the session as it stood then.
  Model rules: gateway-call#EntersOnlyWhenAllowed
- **GWCALL-005**: A handler gets a caller only the way in can make: who asks, in which organization, with which credential, on which connection, from which client, what they were admitted as, and the id of their request. Nothing in the params changes it. The request id is the client's own text: it is for records and for fitting an answer, never for deciding who may do something.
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
- **GWCALL-011**: Every end past the lane is recorded once with the method, the caller, the run it belongs to, how it ended, whether it happened and how long it took. That holds for refusals, for work that ends after its answer, and for a caller that left. The run has the request's id when that is a run's id.
  Required scenarios: refused, answered, late, caller-left, app-call-stopped, the-gateway-writes-one-line-for-each-end, work-past-its-deadline-writes-a-late-line
- **GWCALL-012**: An answer that doesn't fit the wire is refused as too large. For a method that changed something, it is unknown.
  Required scenarios: read-too-large, change-too-large
- **GWCALL-013**: Every method the manifest declares is answered in exactly one place: by an area through the way in, or by the older function. A server that starts has set up every method it leaves to an area, or does not name that method when a session opens. `awayKey.lend` is such a method: only a machine made for a thread sets it up.
  Required scenarios: every-method, only-a-lent-key-waits-in-a-composed-server
- **GWCALL-014**: An installed app and a visitor come in the same way as a person, each past its own checks: the app's rights, or the visitor's share. The handler is told which app and for whom, or that a share admitted the call. An app whose access ended or can't be read is disconnected instead of answered, once its call has a place in its lane. An app refused for lack of a right is in the session journal once, with what it asked for.
  Required scenarios: an-app-comes-in-with-its-right, an-app-without-the-right, what-a-handler-refuses-an-app-is-journaled-once, a-blocked-app-ends-before-the-handler, a-handler-that-breaks-leaves-the-app-connected, a-full-lane-refuses-an-app, an-app-whose-access-cannot-be-read, a-visitor-by-the-share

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
  caller goes, as today, and at its deadline. The contract must name that
  deadline, since a person may take minutes to review such a call.
- The deadline is the method's time limit in the contract, 25 seconds unless the
  method names another ([CONTRACT-022](method-contract.md)). The client waits 5
  seconds longer, so it gets the answer that the time is up.
- A handler that can't tell whether its change happened says so, with its own
  error or a shared one. The group registry gives one error for a change that
  never started and for one that may be saved, so a group change it couldn't
  make is always "can't tell". That is the careful side.
- A request without its `requestId` is refused when its params are read, since
  the contract makes it a required field. Which methods have it is the contract's
  (issue 2634, piece C). The size of an incoming frame stays with the socket,
  which refuses it before there is a request to admit.
- The record-read lane stays with the socket. Its replies hold a socket slot, are
  timed from the moment the frame arrived and have a size of their own, which the
  way in doesn't have yet. `Routes` refuses such a method.
- A person, an installed app and a visitor each have a `Gate` of their own over
  the same routes: `product/areas.rs`, `product/app_session/way_in.rs` and
  `product/visitor/way_in.rs`. An app's gate asks the app's rights and nothing
  about the person's role; a visitor's asks the share. A call that no share had to admit, such as reading,
  reaches its handler as `AdmittedAs::Visitor`, never as `Owner`: the handler's own
  check decides it. Until every method has
  moved, the older handlers of an app or a visitor are asked after the same
  checks, from the same functions. An app and a visitor send one request at a
  time, so only a method that has moved takes a place in a lane for them.
- The gateway's side is `crates/nessa-gateway/src/product/areas.rs`: it asks
  today's session and Cedar checks and writes today's messages. Each end is one
  log line: the run, the method, the caller, how it ended, whether it happened
  and how long it took. An answered request is a debug line, off by default,
  because `gateway.log` is bounded only when the gateway starts. The line names the run and not the request's own id,
  which is text a client chose. An outage is also a failure of the run, and a
  denied call is also in the session journal.
- The socket still takes the place in the lane for every method, so it also
  refuses when the lane is full. It notes the limit and makes no record of an
  end. That moves when the last method has.
- `group.*` is the first to move, to `crates/nessa-gateway-people`, and is the
  example to copy. Until the last area has moved, other methods go to the older
  function in `socket.rs`.
- Whether something happened reaches the client as `applied` on the refusal
  ([CONTRACT-019](method-contract.md)). `product/refusals.rs` is the one place
  that turns this rule's answer into that word.

## How to move a method

`group.*` is the example: `crates/nessa-gateway-people/src/groups`, with its
tests in `crates/nessa-gateway-people/tests/groups.rs`. Move the methods of one
file in `crates/nessa-gateway/src/product` at a time.

1. **Check that it can move.** A method in the record-read lane can't move yet.
   Neither can one that acts on its connection: its window, its terminals, its
   open documents, or closing itself (`Places` in `socket.rs`), nor one the
   socket treats specially around the call, such as `issue.list`. Then look for
   other callers of the old function: `app_session.rs` for installed apps and
   `visitor.rs` for visitors. Both take the way in for a method that an area
   answers, so delete their arms with the old function. A handler that treats an
   app apart reads `AdmittedAs::App`: the app, the person it acts for and its own
   project. `AdmittedAs::Visitor` is a visitor nobody's share admitted yet: refuse what
   the old function refused them, such as `artifact.*` calls that name no chat.
2. **Name its errors.** Give the method its own list of errors in the contract,
   so its handler can refuse only with those.
3. **Name what it needs.** Make one struct in the area's crate that holds the
   ports the handlers use, such as `GroupsArea`. An area never sees
   `ProductRouteState`. Something the gateway did after a change becomes a small
   port in the area's own words, such as `WhoReaches`.
   When a method needs a second right that depends on what it names, such as
   who may see who reaches an owner, the gate asks it: add the method to
   `crates/nessa-gateway/src/product/second_right.rs`. A handler never asks Cedar.
4. **Write a `Handle` for each method.** The params arrive read and the caller is
   already allowed, so a handler asks its ports and answers. It doesn't measure
   its answer, log a refusal or count a lane.
5. **Say whether it happened.** `Because` and `Shared` promise that nothing
   happened. Match every error of the port by name, so that a new one doesn't compile
   until somebody has decided. When a store may have saved the change before it failed, answer
   `Unknown` or `UnknownShared`.
6. **List the methods in `routes()`.** Its time limit comes from the contract
   ([CONTRACT-022](method-contract.md)). A method that may take longer than 25
   seconds says so in `answeredWithin` in `protocol/product/method-facts.json`;
   the client then waits for it too.
7. **Change the owner in the gateway.** Add the methods to `answered_by_areas!`
   in `areas.rs`, take them out of the big match in `socket.rs`, and delete the
   old file with what only it used from `ProductRouteState`. Update what named
   the old file: `sources:` on the state pages, `docs/codebase-structure.md`, and
   the limit for the area in `scripts/architecture/rebuild-budgets.json`.
8. **Put it together** in a file of its area in
   `crates/nessa-server/src/composition/`.
9. **Test it.** Test each handler against stand-ins in its own crate: what
   reaches the ports, every refusal and whether it happened. Keep the old tests
   that go through the gateway, without changing what they expect. Their state
   needs the area set up, as `with_people_area` in
   `crates/nessa-gateway/tests/product/groups.rs` does. If an answer
   does change, say so under "What changes for a person".

A method in neither place doesn't compile, because the match in `socket.rs` names
every method. One in both is an unreachable arm, which clippy refuses. One that
no area sets up fails the test that composes a real server.

## What changes for a person

- A handler that breaks used to close the whole connection without an answer.
  Now that one request is refused and the connection stays.
- A method of the people area that takes more than 25 seconds is now refused as
  unknown, and one that joins an enterprise or renews its pins after two minutes.
  They used to stay unanswered for as long as they ran.
- A gateway without groups refuses a group method as `unknown_method` instead of
  `group_store_unavailable`.
- A list of groups, people or owners too large to send is refused as `response_too_large`. It used to
  close the connection.
- Params sent as a list instead of an object are refused. They used to be read by
  position, which the contract never offered.
- When it isn't known whether a group change was saved, open documents ask again
  who may read them. They used to ask only after a change that was known to be saved.
- `person.*` and `owner.*`: params that can't be read are refused as
  `invalid_request` first, also where the identity provider manages people. A
  gateway without groups or people refuses every method of the people area as
  `unknown_method`, after the checks of who may ask. When the user pool refuses the second half of a
  change, the answer is `person_store_unavailable`, and it says that the change may
  have happened. It used to be a code that promised nothing had changed.
- `enterprise.*`, `directory.search`, `directory.teams` and `org.policy.*`: a
  paired device is refused before its params are read. A `revision_conflict` now
  says the revision there is, after asking the authority for its newest view. If
  that can't be read, the answer is `enterprise_unavailable`, and a
  `person.rename` in an enterprise answers `person_store_unavailable`. Params that can't be
  read are refused before a missing enterprise is. A refused leave says that
  nothing happened, which is said of the leave: that it was asked is recorded. A
  join, a leave or an admin's change whose answer was lost says that it may have
  happened. When it isn't known whether an organization rule was saved, open
  visits are checked again.
- `mcpServers.*`: params that can't be read are refused as `invalid_request`, also
  where the gateway manages no servers, and so is a malformed server id before the
  list is read. Signing in and out say why the list couldn't be read, where they said
  `mcp_servers_not_found`. A list must fit one frame for the longest request id,
  with room for the sign-in of each remote server, so a save near that limit is refused
  sooner. A refused sign-in says that something may have happened, because the last one
  was already given up and the provider may have been asked. A method that may ask the
  provider has 70 seconds, and signing in two minutes.
- `github.*`: params that can't be read are refused as `invalid_request` first, also
  while the vault is locked. `github.repositories` refuses as `vault_locked` when the
  vault was locked while it read, as the feed already did. A comment, a reaction or a
  sign-out whose end isn't known says that it may have happened. A method that waits for
  GitHub has two minutes, and one about the sign-in half a minute more, because they wait for each other.
- `record.*`: a write or a delete refused for its key, its value, a conflict, a full
  store or an app that is gone says that nothing happened. A person whose params can't
  be read is refused as `invalid_request` instead of `forbidden`.
- `artifact.library`, `.opened`, `.chats`, `.create`, `.rename`, `.move`, `.delete`,
  `.link` and `.unlink`: a gateway without chats, or without a store for artifacts,
  refuses them as `unknown_method`. A change that was refused says that nothing
  happened, and one whose end the store didn't tell says that it may have. Opening in a
  chat that was deleted says `conversation_not_found`.
- `artifact.get`, `.versions`, `.comments`, `.replies`, `.comment`, `.reply`, `.resolve`
  and `.revise`: a gateway without chats, or without a store for artifacts, refuses them
  as `unknown_method`, and a deleted chat is `conversation_not_found`. What the store
  can't answer is `temporarily_unavailable`, also when it was an agent that did not start.
- `issue.readText`, `.children`, `.readGithub`, `.update`, `.setStatus`, `.handOff`,
  `.setHelper`, `.comment` and `.linkExternal`: params that can't be read are refused as
  `invalid_request` before it is asked whose issues they are. A change whose save didn't
  answer says that it may have happened, and so does a hand-off to a new thread when it
  isn't known whether the thread was started. That thread is deleted, unless it does lead the issue.
  `.readGithub` has two minutes, because it may ask GitHub many times, and a hand-off to a
  new thread as long as starting a chat.
- An installed app or a visitor gets the same treatment for a method that has moved: a
  deadline, an answer when the handler breaks, and `temporarily_unavailable` when the
  gateway is full. A visitor's answer that is too large to send is refused as
  `response_too_large`. They used to have none of these.
- `org.keys`, `org.attestGateway`, `org.attestSession` and `share.offer*`: a paired
  device is refused as `forbidden` instead of `not_a_member`, and when the check
  can't be read the answer is `temporarily_unavailable` instead of
  `org_unavailable`. Our window handles both. A gateway that pairs no
  devices never offered these methods, and now refuses them as `unknown_method`. A
  registration, a guest session, an offer or a withdrawal whose save failed says
  that it may have happened. A refused guest session says that nothing happened,
  which is said of the session: that it was asked is recorded.
- `org.link` and `org.unlink`: when the link couldn't be read or saved, the answer
  says that it may have happened, and visits from this gateway look at the link
  again.
- `guest.key`, `guest.dial` and `guest.hangUp`: a refusal says that nothing happened,
  which is said of the call: visits of a link that is gone still end.
- `guest.refresh`: when the link can't be read or the change can't be written down, the
  answer is `temporarily_unavailable` instead of `guest_session_ended`. The held session
  is unchanged either way.
- `owner.transfer`: params that can't be read are refused before a gateway without
  conversations is. When the move broke off after a part of it was saved, the answer says
  that it may have happened. Giving work to a group, here or by `channel.create` with a
  group as its owner, holds the registry's admission from before the policy reads who is
  in the group until the owner is written.
- `visitor.statement`: when the registry can't be read, or there is no journal to write in,
  the answer is `temporarily_unavailable`, and nobody is vouched for.
- `profile.*`, `connector.*` and `githubApp.*`: params that can't be read are refused before
  a missing store is. A request id used before with other params is refused as
  `request_reused` instead of `invalid_request`. When the save of a profile, a connector
  or a sign-in got no answer, the refusal says that it may have happened. A GitHub App
  connector whose name or owner is not well formed is refused before GitHub is asked.
  Any refusal of `connector.authorize` that comes after the service was asked says that it
  may have happened, because a client may be registered there. `connector.authorize` may
  take 120 seconds, and `connector.create`, `.remove` and `.revoke` 70, because each can
  wait for the service or for GitHub. A gateway that can't hold the sign-in still refuses
  every change as unavailable.
  `connector_busy` and `audit_unavailable` are gone from the connector codes: nothing
  gave them.
- `org.unlink`, `org.linkStatus` and `guest.key` take no params, and now refuse any as
  `invalid_request`.
- `credential.*` and `browser.loginCode`: params that can't be read are refused as
  `invalid_request` before a missing store is, and a gateway without a store answers
  `credential_store_unavailable`, also where it used to say `internal_error`. A
  webhook credential that was issued but whose webhook couldn't be set up is
  refused as `credential_store_unavailable`, and the answer says that it may have
  happened. A refused `credential.revoke` that took back a waiting login code says
  so too.
- `share.grant`, `share.revoke`, `share.list`, `share.received`, `share.chats` and
  `share.candidates`: a paired device that may not ask, and params that can't be read,
  are refused before a gateway without conversations is. When the shares couldn't be
  saved or read back, the answer to a change says that it may have happened. When the
  teams, the linked organization or the caller's sign-in couldn't be read, it says that
  nothing happened. The answer to a change is about the share: another organization is
  told of it afterwards, and told again until it hears.
- `directory.share` and `directory.revoke`: when the grant couldn't be saved, the
  answer says that it may have happened. When the pairing or the folder couldn't be
  read, it says that nothing happened.
- `conversation.share`, `conversation.unshare` and `conversation.shares`: params of the
  wrong shape and an id that is no chat's are refused first, also for a paired device
  and on a gateway without conversations. When the pairing or the webhooks couldn't be
  read, the answer to a change says that nothing happened, and when the grants couldn't
  be read or saved, that it may have happened. A chat that couldn't be read is the
  first on a gateway with webhooks, which reads it before the change begins, and the
  second on one without. Every store that fails is `conversation_storage_unavailable`.
- `boat.*`, `agent37.*`, `cloud.read`, `cloud.choose` and `cloud.aws.*`: a change whose
  save failed, or whose new state couldn't be read back, says that it may have happened. So does
  a key or token that a cloud refused after it had begun to set up the workspace for it,
  choosing Boat when its sign-in has run out, because that sign-in is then forgotten, and
  leaving Agent37 with a locked vault, because new boxes may already go to Boat again. A
  gateway on Windows refuses the first four as `unknown_method`, and an installed app is no longer offered a method its gateway doesn't answer. When the vault or a cloud
  fails in a way that only making a box can, the answer is `temporarily_unavailable`.
- `compute.*`: a refusal whose cause is the provider's own words now holds them as
  `reason` in its details. They used to be in the message, which is now only the code.
  Settings reads them there. A size, time or script outside the limits is told by its code alone. Once a provider was
  asked to start, stop or run something, its refusal says that it may have happened, because
  a part of it can have. So does a change that couldn't be recorded, and an account that
  couldn't be saved or forgotten.
- `agentAccount.*`: a `revision_conflict` now says the revision there is. A change that
  couldn't be saved, or whose key couldn't be kept or put back, says that it may have
  happened. One that breaks answers `account_store_unavailable`, and one
  that takes more than 25 seconds is refused as unknown.
- `agents.*`, the agents' programs: params that can't be read are refused as
  `invalid_request` before a gateway without agents says so. `agents.list` says
  `temporarily_unavailable` when the list can't be made, where it said that no agents
  are configured. For the native hooks, the launch source and the restart that applies
  it, a record that couldn't be written is `agent_runtime_audit_failed` instead of
  `audit_unavailable`, a choice that couldn't be stored is
  `agent_runtime_storage_failed`, and a request id used for another choice is
  `request_reused` instead of `invalid_request`. A gateway that can't start itself
  again says `gateway_cannot_restart` instead of `unsupported`. Our windows show the
  same words for these as before.
- `remote.*`, `cloud.boxes.*`, `pairing.*`, `phone.*`, `peer.*`, `vault.*`, `budget.*`,
  `modelAccount.*`, `modelUsage.list` and `usage.summary`: params of the wrong shape are
  refused as `invalid_request` before a missing part or a locked vault is. Each is
  refused as unknown after 25 seconds, or after the longer time its contract gives when it waits for
  another computer, a cloud, a model provider or the cost of a passphrase.
- `remote.*`: a change whose list couldn't be read or saved says that it may have
  happened. A gateway that keeps no other gateways refuses all four as `unknown_method`, where
  it said `remote_not_configured`.
- `cloud.boxes.*`: a gateway without Cloud Boxes, and every gateway on Windows, refuses
  them as `unknown_method`, which our windows read as a gateway that has no cloud. Once a cloud was asked for something, or the record of
  a box couldn't be saved, the refusal says that it may have happened.
- `pairing.*` and `phone.*`: a change that couldn't be saved or written down says
  that it may have happened. A list where `phone.authorize` wants an object inside its
  params is read by position, as in the other methods; what the phone signed is still checked. `phone.endpoint` reads `null` as no params, as
  the other methods do.
- `peer.*`: a refusal of `peer.enroll` that comes after the other gateway began an
  enrolment says that it may have happened, because it used one of the invitation's
  attempts there. A code for another gateway is told before that.
- `vault.*`: `vault_forbidden` is no longer a code of the wire, because no method gave
  it. Our windows still use the word for a connection that may not manage the vault, which
  the gateway says as `forbidden`. The account keys that providers borrow are lent when the
  vault has opened, before GitHub is restored. A passphrase change that left the old
  passphrase in place says that something may have happened, because it locked the vault.
- `budget.*` and `modelAccount.*`: a request id used before for another command is
  refused as `request_reused` instead of `invalid_request`. A change that couldn't be
  saved, whose request id couldn't be looked up, or whose key couldn't be kept or put back, says that it may have happened.
- Everything else answers as before, with the same codes.

## Adversarial review

Three rounds for the frame and its models, then an authority review and two adversarial rounds for the first area. What they changed: a method whose area is never set up now fails a test of the composed server; every end leaves one line, and an answered one only at debug, because `gateway.log` is bounded only at a start; each area names every refusal of its registry, so a new one doesn't compile until it is mapped; and a change whose outcome is unknown counts as one that may have happened, for the caller and for what depends on it. Nothing is open.
