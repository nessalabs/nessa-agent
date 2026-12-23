# Feature: The sessions area reaches chats through its own ports

## User intent

Saurav, 2026-12-23, on the client and server SDKs: "build this safely the goal
is to maximally cover this decrease our build times and blat raidus for any
change use DDD to properly seperate concers and build hexagoanl design and
dependency inversions and such so we can maximally test everything". It is part
of [#2634](https://github.com/nessalabs/nessa-agent/issues/2634), piece P.

Today every chat method is one arm of one function in nessa-gateway that calls
one service with everything on it. An edit there recompiles 233,000 lines, and
no arm can be tested without a gateway and that service. After this, a chat
method is a typed handler in `nessa-gateway-sessions` that knows small traits of
its own: a door that says whether the caller may touch the chat, and what to do
with it. A handler's tests need no gateway, disk or network; the shared tests
use a temporary folder where the real store needs one.

## Observations and assumptions

- Who may touch a chat is decided by functions of nessa-gateway: whether a paired
  phone may use it, and whether it is another gateway's copy that is only read
  here. The door is one question in front of them. Their rules and Cedar's stay
  where they are.
- The door names the person the work is done as. A person a share let in works
  as the chat's owner, so a handler never works that out from the connection.
- The conversation service says why it refused. `refused_command` in
  nessa-conversation says, once for each command, whether it did nothing.
  Which refusals can only come before the first write was read from the
  service's code. Every other refusal is "unknown", also when nothing happened.
- For a new chat, "nothing happened" means that nothing was said in it. A chat
  whose agent did not start may be on record, and the same request opens it.
- The same word can come before or after the work. "Deleted" from a send is a
  refusal, but a send that was already taken can end with it too, when the chat
  is deleted meanwhile. Only the service knows which, so it marks a failure that
  came after the work began (`AfterItBegan`). The word sent stays the same.
- An answer speaks of its own call, never of an earlier try of the same request.
  A repeat that is refused at the door says that nothing happened, and that is
  true of the repeat. A caller that lost an earlier answer still doesn't know
  about that try, and only the caller knows that there was one. Until a repeat
  succeeds or the chat is read, it has to keep saying so.
- A mode, model or agent choice that finds its request id on record for another
  choice counts as begun: the service can't tell there whose record it is.
- Setting a chat's profile, resetting its sandbox, holding back an auto pick,
  settling a decision and changing a project rule are not listed yet. Nobody
  has read where each of them first writes, so they answer "unknown" as before.
- Deleting writes a mark first and cleans up after. Not found
  comes before any write, and a reused request finds the mark already there and
  leaves it as it is. A bad request can also
  come from ending an earlier deletion, so the adapter asks for the request's
  own check first and calls any later one unknown.
- The answer's `applied` says whether this request changed something. The
  refusal's `applied` says whether a failed one may have. They are two facts.
- A person's own app reaches these methods. An installed app, a guest and a
  visitor from another gateway are refused each of them before any handler.

## Requirements

- **SESSAREA-001**: A change to a chat asks the door once, for this caller, chat and request, before anything is tried, and is done as the person the door names. It says what to ask of the policy when the chat is already deleted: a deletion may finish erasing it, any other change is asked as usual and refused. A door that stays shut is told as it says, nothing is tried, and the refusal says that nothing happened.
  Required scenarios: asked-once, shut, a-door-tells-why, works-as-the-person-the-door-names
- **SESSAREA-002**: A chat id that is none is refused before the door. Anything else wrong with the request is told only to someone the door let in.
  Required scenarios: bad-id, bad-title
- **SESSAREA-003**: A failed change says that nothing happened only when it was refused before its first write. A write that did not answer, a deletion left unfinished and work that broke are unknown.
  Required scenarios: lost-answer, write-fails-or-breaks, deletion-write-fails, deletion-unfinished, late-bad-request
- **SESSAREA-004**: Renaming, archiving, unarchiving and deleting a chat do the same through the stand-in and through the conversation service: a repeat changes nothing, a chat nothing was said in stays unlisted, a deleted chat refuses every change, the request that deleted a chat is known again, and nobody changes a chat that isn't theirs.
  Required scenarios: contract-on-the-stand-in, contract-on-the-service
- **SESSAREA-005**: A deletion keeps the chat's files unless the request says to delete them.
  Required scenarios: not-said-or-said-no, said-yes
- **SESSAREA-006**: Reply styles do the same through the stand-in and through the conversation service: nothing chosen is plain, a channel follows the person's own level until it chooses, a choice is kept once under who made it, and a channel that isn't theirs is not found.
  Required scenarios: contract-on-the-stand-in, contract-on-the-service
- **SESSAREA-007**: A reply style is answered as it is kept: the person's own choice for each role, the channel's when one is named, and the one that counts.
  Required scenarios: each-choice-is-answered-as-it-is-kept, a-channel-shows-both-levels
- **SESSAREA-008**: A change to reply styles is recorded under the person connected, their credential and this request.
  Required scenarios: a-change-names-the-person-and-the-request
- **SESSAREA-009**: A reply style request that makes no sense, or names a channel that isn't theirs, changes nothing and says so. One whose answer is lost is unknown.
  Required scenarios: a-request-that-makes-no-sense-changes-nothing, a-channel-not-found, null-is-refused, lost-answer
- **SESSAREA-010**: Remembered permission answers are listed and revoked only for someone whose membership, read for this request, makes them an owner here. A sign-in that is over and a membership that can't be read are refused before the rules are asked. A member is refused by the policy, which the rules ask first. Each refusal says that nothing happened.
  Required scenarios: owner-lists-and-revokes, member, sign-in-over, membership-unread
- **SESSAREA-011**: A revoked rule is gone once, and the revocation is recorded under the person connected, their credential and this request. One whose answer is lost is unknown, and a request id that can't be recorded changes nothing.
  Required scenarios: revoked-once, lost-answer, bad-request-id
- **SESSAREA-012**: A gateway that runs no conversations answers each of these methods with the code it has for that, and nothing is tried.
  Required scenarios: no-chats, no-reply-styles, no-permission-rules, no-voice, voice-without-chats
- **SESSAREA-013**: Every cause behind a refusal by the conversation service is in the log beside its method and code, because the answer has room for one.
  Required scenarios: causes-are-logged
- **SESSAREA-014**: Through a running gateway, a person's app names, archives and deletes a chat, remembers an answer, lists and revokes it, and chooses a reply style, each answered as before.
  Required scenarios: a-chat-from-name-to-deletion

- **SESSAREA-015**: A deletion is answered with its own result for as long as one may take, which is longer than other methods get, because the chat's agent is stopped and asked to delete its session first. One that never ends is refused as unknown before the client stops waiting.
  Required scenarios: the-longest-deletion, a-deletion-without-end, before-the-client-gives-up
- **SESSAREA-016**: The live gateway and this area give one answer to whether a refused chat command happened, from one place, for that command. It says that nothing happened only for a refusal that comes before that command's work, or that the work itself reports as not applied. A command that isn't listed there can't tell.
  Required scenarios: refused-before-the-work, cannot-tell, same-words-after-the-work, said-by-the-work-itself, a-method-that-is-not-listed-cannot-tell, a-send-whose-chat-is-deleted-as-it-is-taken-may-have-happened, an-accepted-send-that-cannot-be-described-may-have-happened, a-repeat-refused-by-a-deleted-chat-speaks-of-itself-only, a-steer-that-fails-after-it-was-saved-may-have-happened, a-start-fresh-that-stopped-the-agent-and-opened-none-may-have-happened, the-live-gateway-says-what-the-service-knows

- **SESSAREA-017**: A voice call about a chat starts only after the door lets the caller in. Until then nothing is asked of the provider and nothing recorded, and the refusal says that nothing happened. A request names either one chat or the waiting decisions.
  Required scenarios: let-in, shut, one-thing-to-talk-about
- **SESSAREA-018**: A call about the waiting decisions is told only the decisions of chats the caller may read. The automatic pick is paused once the call has started, and not before; from then until it ends, the conversation service itself knows that a call is live.
  Required scenarios: only-readable-chats, paused-once-started, not-started-not-paused, a-grant-not-recorded, the-service-knows-the-call
- **SESSAREA-019**: A read during a call needs the caller's own live grant, a decision that waits, and a chat they may read. Every read with a well-formed grant and decision is recorded with what it named and how it ended. One that can't be recorded isn't answered.
  Required scenarios: answered-and-recorded, each-tool-reads-what-it-names, no-live-grant, nothing-to-read, a-chat-not-theirs-to-read, not-recorded-not-answered, a-read-that-makes-no-sense
- **SESSAREA-020**: Only the person who began a call renews or ends it. The end of their last call ends the pause. An end that isn't written down is unknown and is left for the sweeper, and so is one that isn't recorded.
  Required scenarios: only-who-began-it, the-last-call-ends-the-pause, a-lost-stamp-is-left-for-the-sweeper, an-end-that-is-not-recorded
- **SESSAREA-021**: A refused voice key or call says that nothing happened only when that is certain: it was refused before a key or a call was tried, the vault is locked, there is no key, the key could not be read for a call, or the provider refused it. Saving or forgetting a key that the vault or the record did not answer is unknown, also when only the first read failed, and so is a call that the provider or the record did not answer.
  Required scenarios: the-key-is-kept-and-forgotten, locked, storage-gone, a-change-not-recorded, a-call-that-may-have-been-made
- **SESSAREA-022**: Waiting decisions do the same through the stand-in and through the conversation service: one waits for the person it was asked of and for nobody else, one not shown yet and a request for more access aren't told, a read needs the decision to wait in that chat, and the end of a pause never moves back.
  Required scenarios: contract-on-the-stand-in, contract-on-the-service
- **SESSAREA-023**: Through a running gateway, a person's app saves a voice key, talks about a chat and about a waiting decision, reads for it, and ends the call.
  Required scenarios: a-voice-call-from-key-to-end

## Plan

- `area.rs`: `SessionsArea` puts the area together, for the server and for the
  gateway's own tests. Each hands it a door, the service and the stores.
- `door.rs`: `ChatDoor`. It answers `Opened`, the chat and who acts on it. A
  port that touches a chat takes an `Opened` and nothing else about the caller,
  so skipping the door means making one up by hand. The tests hold that it is asked.
- `upkeep`: `ChatUpkeep` (rename, archive, delete), `UpkeepArea` with its
  handlers. Further groups follow the same shape: creating, sending, reviewing,
  sharing, moving, ending, reading, tools.
- `conversation_service`: the only folder that knows `ConversationService`. One
  public method of the service per call. What a refusal of it means comes from
  `refused_command::applied`, which the live gateway asks too.
- `reply_styles`: `ReplyStyleChoices` (read, choose) and its two handlers. They
  touch no chat, so they ask no door. Cedar still decides about a channel inside
  the service.
- `permission_rules`: `KeptRules` (list, revoke) and its two handlers. The
  membership read for the request says whether the policy is asked about an owner
  or a member (`RulePrincipal::current`, which answering a review uses too).
- `voice`: the voice key and the calls (`VoiceCalls`, its provider, vault entry
  and record), moved here whole from nessa-gateway, with the seven handlers in
  `key.rs`, `calls.rs` and `reads.rs`. `CallDoor` says which chats a call may
  read and be about, `WaitingDecisions` what waits and what a read finds, and
  `AutoPickPause` keeps the pause, for the handlers and for the lease sweeper.
- `contract_tests` and `stand_ins`, behind `contract-tests`, as in
  [shared port tests](../../../docs/design/port-tests.md).
- One call is one question to the door and one to the port, O(1) here.

- The real door is `product/chat_access.rs` in nessa-gateway. These methods are
  the owner's, so it refuses whoever came in through a grant or a share. The
  first method a share may use brings that part with it. A live chat is
  asked for as `Act` whatever the handler named, a deleted one as what it named.
  `composition/sessions_area.rs` in nessa-server puts the area together. A gateway
  without conversations gets the same area over `NoConversations`.
- `product/call_access.rs` beside it answers `CallDoor`: reading a chat, and
  starting one by voice, are still the gateway's questions to Cedar.
- The other chat methods are still arms of `product/conversation.rs`. They move
  here group by group.

## What changes for a person

- A gateway without conversations refuses a malformed request as such, before it
  says that it has none.
- A gateway without voice does the same for a voice request whose params don't
  have the shape of the schema: they are refused as such, before it says that
  there is no voice. `voice.status` and
  `voice.forgetKey` take params left out or null as none, like every method that
  has none.
- What the way in changes for every method is in
  [its own list](gateway-call.md#what-changes-for-a-person).
- Everything else answers as before, with the same codes. A reply style sent
  with `channelId` or `text` as null is still refused, now by the params
  themselves (`x-refuses-null` in the schema).

## Checks

| Rule | Check |
| --- | --- |
| SESSAREA-001, 002, 005 | `crates/nessa-gateway-sessions/tests/upkeep.rs`, tests named `spec_sessarea_<number>_<scenario>` |
| SESSAREA-003 | the same file for the handlers, `tests/upkeep_contract.rs` and `src/conversation_service/upkeep.rs` for the service |
| SESSAREA-004 | `tests/upkeep_contract.rs` |
| SESSAREA-006 | `tests/reply_styles_contract.rs` |
| SESSAREA-007 to 009 | `tests/reply_styles.rs` |
| SESSAREA-010, 011 | `tests/permission_rules.rs` |
| SESSAREA-012 | `tests/upkeep.rs`, `tests/reply_styles.rs`, `tests/permission_rules.rs`, `tests/voice.rs` |
| SESSAREA-013 | `tests/upkeep_contract.rs` |
| SESSAREA-015 | `tests/deletion_deadline.rs`, against `protocol/defaults/agent-startup-budgets.json`; the limit is the method's own (CONTRACT-022) |
| SESSAREA-014 | `verification/eval/turns/stories/sessarea-a-chat-from-name-to-deletion.ts` |
| SESSAREA-016 | `crates/nessa-conversation/tests/conversation/refused_command.rs`, `mutation_commands.rs`, `handoffs.rs`, `crates/nessa-gateway/tests/conversation/gateway_refusals.rs` |
| SESSAREA-017 to 021 | `tests/voice.rs`, `tests/voice_pause.rs`; the door behind them in `crates/nessa-gateway/tests/product/socket/voice.rs` |
| SESSAREA-022 | `tests/decisions_contract.rs` |
| SESSAREA-023 | `verification/eval/turns/stories/sessarea-a-voice-call-from-key-to-end.ts` |

## Adversarial review

An authority review and an adversarial review, 2026-12-23, found no case where
"nothing happened" is said falsely. They found that a deletion whose first write
is not answered had no test, that no test showed work being done as the person
the door names, a second word for an action the policy already names, and two
sentences here that claimed too much. All are fixed.

Before the area was connected, an authority review and an adversarial review of the whole change found that a deletion was cut off after two minutes although one may take almost four, that a gateway without conversations called a refused reply style unknown, that the gateway's tests put the area together with their own copy of the server's code, that who counts as an owner was decided in two places, and that no test held the refusal for another gateway's copy. All are fixed, and each has a test.
