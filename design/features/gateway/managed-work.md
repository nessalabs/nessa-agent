# Manage what you make

## User intent

Saurav, 2026-12-25, on the gaps of the SDK: "find out what are the good primitives
to build and compose on", and "it's not about the page page is just the ui it's about
the primitives that client and server has".

A program that opens an issue or starts a chat has to look after it: change it, hand
it on, comment on it, close it. It does so with the same calls Nessa's own apps use.
What a caller may do is asked beside the call and is not another call. A program whose
connection breaks sends its request again and gets one issue, one lead chat and one
comment.

Part of [#2865](https://github.com/nessalabs/nessa-agent/issues/2865).

## Observations and assumptions

- The person's own apps could already do all of this. A caller with a plugin's key
  could open and read issues, and start, message, stop and fork its chats, but could
  not touch either afterwards.
- `issues.create` and `issues.addComment` were `once`: after a lost answer a caller had
  to read the board and guess.
- With `startLead` a create makes two things in two stores, the chat first. Either can
  be there when the request comes again.
- A comment of the person wakes the lead. A lead's tools work for the chat's owner only.

## Decisions

- **The request names what it makes.** The id of the issue or the comment is a digest of
  the board, who asked and the `requestId`. The lead chat's id is a digest of the
  issue's. Nothing else has to be kept to find them again, and another caller with the
  same `requestId` names something else. What was asked is kept as a digest beside the
  row, in the same write. Rejected: ids the caller makes, which is a second way to
  name a request and lets one caller try another's ids; a table of requests, which can
  disagree with the rows.
- **The stored issue is looked for first**, after the caller's access to the project and
  before the parent, a named chat or a new one. A repeat is answered with the issue as
  it is now.
- **An unsure start or save keeps the lead chat.** The next try finds it, and one that
  comes while the first is still starting the chat waits for it. A start that broke off
  is not taken up again: the next try takes that chat away. A definite refusal takes
  it away as before, and that request is then used up: a try after it answers
  `session_not_started`, and the caller asks under a new id.
  [The model](../../../docs/state/services/gateway/issue-request.md) tries every order.
- **Rights are a layer over the calls.** Opening a method to a key is one row in the
  contract. The issue's timeline names the program and its person.
- **Naming a chat for an issue uses that chat**, so a program needs what sending to it
  needs: a right to change chats, and a chat it may send to.
- **A program's comment wakes nobody.** The lead reads it with the issue. A program that
  wants the agent to act sends a message, which asks for the right to do that.
- **A refusal says what is missing.** `not_allowed` names the right that the key lacks,
  or says that the method is open to no key. It is worked out from the method, what kind
  of thing the call asks for and the rights held, never from what the call named, so it
  does not tell whether that exists.
- **A caller can ask what it may do now.** `connection.get` answers for every caller, and
  for a plugin's key with the methods its rights open at that moment. It waits for no
  other call, since a client also asks it to learn whether the gateway is still there.
- **Still closed:** `issues.getGithub`, which reads with the person's own sign-in;
  `sessions.addNote`, which reads as the person's words; deleting, moving, access, and
  answering for the person.
- Left for later: changing a chat's model or agent, taking back a queued message and
  following the chat list wait for the agent API's next part. Telling a plugin's author
  which file and rule broke belongs with tools for writing plugins.

## Rules

- **MANAGE-001**: The same `issues.create` by the same caller, sent again or twice at once, opens one issue and answers with it as it is now. The same request id with anything else in it is refused `request_reused`. Another caller's request id is its own.
  Required scenarios: the-same-request-opens-one-issue, two-requests-at-once-open-one-issue
  Model rules: gateway-issue-request#OneIssue, gateway-issue-request#ToldWhatIs
  Tier: pr
- **MANAGE-002**: The same `issues.addComment` writes one comment. With another text or on another issue it is refused `request_reused`.
  Required scenarios: the-same-request-writes-one-comment
  Tier: pr
- **MANAGE-003**: A request that starts a lead chat starts one, whatever broke off in between and also over another connection with the same key. Under another key the stored issue is found, and a chat whose issue was not stored yet is refused `request_reused`. A repeat finds the stored issue before it looks at its parent, its named chat or a new one. A start or a save whose end isn't known keeps the chat for the next try, and two at once share one chat. A chat whose start broke off is taken away by the next try. A chat that is gone is not started again.
  Required scenarios: a-repeat-finds-the-issue-before-it-looks-at-the-rest, a-save-whose-end-is-not-known-keeps-the-lead-chat, the-lead-chat-of-a-repeat, a-lead-that-is-gone-is-not-started-again
  Model rules: gateway-issue-request#OneChat, gateway-issue-request#StoredIsFound, gateway-issue-request#UnsureKeepsChat, gateway-issue-request#NoDeadStart, gateway-issue-request#NoBrokenLead
  Tier: pr
- **MANAGE-004**: With `issues.read` a program reads an issue's long text and what is under it, and with `issues.change` it edits the issue, moves its status, gives and takes its lead and helpers, comments and links it: in its own project, or in any of the board's with the everywhere right. A parent is one it can reach. The timeline names the program and its person.
  Required scenarios: a-plugin-manages-issues-as-itself, only-its-own-project, everywhere-reaches-the-whole-board, a-program-manages-what-it-made
  Tier: pr
- **MANAGE-005**: A program's comment stays on the timeline and starts no turn.
  Required scenarios: a-plugins-comment-stays-on-the-timeline
  Tier: pr
- **MANAGE-006**: A program names an existing chat as lead or helper only with a right to change chats, and only a chat it may send to. Taking a lead or helper away needs neither.
  Required scenarios: a-call-that-names-a-chat-for-an-issue-says-so, app-names-a-chat-it-may-send-to, only-a-chat-it-may-send-to
  Tier: pr
- **MANAGE-007**: A `not_allowed` to a program names the right it lacks, or says that the method is open to no program. It is the same for a thing that exists and one that doesn't. When no right is lacking it names none.
  Required scenarios: a-refusal-names-the-missing-right, it-names-only-a-right-that-would-help, the-client-tells-what-is-missing
  Tier: pr
- **MANAGE-008**: `connection.get` answers every caller. A program is told the methods its rights open. When the person changes them its connection ends, and the next one is told what is open then. It is answered while another call runs, however many wait.
  Required scenarios: a-program-asks-what-it-may-do, it-is-answered-while-a-slow-call-runs-and-the-queue-is-full, a-program-manages-what-it-made
  Tier: pr
- **MANAGE-009**: With `sessions.read` a program reads its chats' running turn and transcript and searches it, and with `sessions.change` it renames, archives and brings back its chats. Of other chats only with the everywhere rights.
  Required scenarios: a-plugin-renames-and-archives-its-own-chat, a-program-manages-what-it-made
  Tier: pr

## Checks

- MANAGE-001 to 005: tests named `spec_manage_<number>_…` in
  `crates/nessa-gateway-work/tests/issues/repeats.rs`, over the real issues service and
  its store, and in `crates/nessa-issues/tests/infrastructure/store.rs`.
- MANAGE-003 over the real chats: `crates/nessa-gateway/tests/conversation/owner_phone_tasks.rs`.
- MANAGE-006: `crates/nessa-gateway/tests/product/app_session.rs`, the row
  `app-names-a-chat-it-may-send-to` in `nessa-auth`'s policy table.
- MANAGE-004 and 006 to 009 over a real socket:
  `crates/nessa-gateway/tests/product/socket/installed_apps/managed_work.rs`,
  and for a slow call `following.rs` beside it.
- MANAGE-007 in the client: `packages/nessa-client/src/application/not-allowed.test.ts`.
- `pnpm eval --only MANAGE-004` runs a plain program over the client on a real server.

## Cost

A repeat of `issues.create` is one read by id. A refusal asks the policy at most once for
each right the call can need, three at the most, and only after a refusal.
