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
method is a typed handler in `nessa-gateway-sessions` that knows two small
traits: a door that says whether the caller may touch the chat, and what to do
with it. Its tests need no gateway, disk or network.

## Observations and assumptions

- Who may touch a chat is decided today by three functions in nessa-gateway, in
  this order: who the chat is opened as, whether a paired phone may use it, and
  whether it is another gateway's copy that is only read here. The door is one
  question in front of all three. Their rules and Cedar's stay where they are.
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
- A request id that was used before for another choice counts as begun, because
  its earlier use may have changed something.
- Deleting writes a mark first and cleans up after. Not found
  comes before any write, and a reused request finds the mark already there and
  leaves it as it is. A bad request can also
  come from ending an earlier deletion, so the adapter asks for the request's
  own check first and calls any later one unknown.
- The answer's `applied` says whether this request changed something. The
  refusal's `applied` says whether a failed one may have. They are two facts.
- Nothing here is reached by a person yet. The gateway keeps answering these
  methods itself until this area is set up in its place, and the real door
  arrives with that change.

## Requirements

- **SESSAREA-001**: A change to a chat asks the door once, for this caller, chat and request, before anything is tried, and is done as the person the door names. It says what to ask of the policy when the chat is already deleted: a deletion may finish erasing it, any other change is asked as usual and refused. A door that stays shut is told as it says, nothing is tried, and the refusal says that nothing happened.
  Required scenarios: asked-once, shut, works-as-the-person-the-door-names
- **SESSAREA-002**: A chat id that is none is refused before the door. Anything else wrong with the request is told only to someone the door let in.
  Required scenarios: bad-id, bad-title
- **SESSAREA-003**: A failed change says that nothing happened only when it was refused before its first write. A write that did not answer, a deletion left unfinished and work that broke are unknown.
  Required scenarios: lost-answer, write-fails-or-breaks, deletion-write-fails, deletion-unfinished, late-bad-request
- **SESSAREA-004**: Renaming, archiving, unarchiving and deleting a chat do the same through the stand-in and through the conversation service: a repeat changes nothing, a chat nothing was said in stays unlisted, a deleted chat refuses every change, the request that deleted a chat is known again, and nobody changes a chat that isn't theirs.
  Required scenarios: contract-on-the-stand-in, contract-on-the-service
- **SESSAREA-005**: A deletion keeps the chat's files unless the request says to delete them.
  Required scenarios: not-said-or-said-no, said-yes
- **SESSAREA-006**: The live gateway and this area give one answer to whether a refused chat command happened, from one place, for that command. It says that nothing happened only for a refusal that comes before that command's work, or that the work itself reports as not applied. A command that isn't listed there can't tell.
  Required scenarios: refused-before-the-work, cannot-tell, same-words-after-the-work, said-by-the-work-itself, a-method-that-is-not-listed-cannot-tell, a-send-whose-chat-is-deleted-as-it-is-taken-may-have-happened, an-accepted-send-that-cannot-be-described-may-have-happened, a-repeated-command-to-a-chat-deleted-meanwhile-may-have-happened, a-steer-that-fails-after-it-was-saved-may-have-happened, the-live-gateway-says-what-the-service-knows

## Plan

- `door.rs`: `ChatDoor`. It answers `Opened`, the chat and who acts on it. Each
  port of the area takes an `Opened` and nothing else about the caller, so
  skipping the door means making one up by hand. The tests hold that it is asked.
- `upkeep`: `ChatUpkeep` (rename, archive, delete), `UpkeepArea` with its
  handlers. Further groups follow the same shape: creating, sending, reviewing,
  sharing, moving, ending, reading, tools.
- `conversation_service`: the only folder that knows `ConversationService`. One
  public method of the service per call. What a refusal of it means comes from
  `refused_command::applied`, which the live gateway asks too.
- `contract_tests.rs` and `stand_ins`, behind `contract-tests`, as in
  [shared port tests](../../../docs/design/port-tests.md).
- One call is one question to the door and one to the port, O(1) here.

Left for the change that sets the area up: the real door with the shared test it
must pass (a live chat is asked for as `Act` whatever the handler named, a
deleted one as what it named), the end of the four old arms in the gateway with its tests run on this
path, a conversation run that uses the four methods, and the log of every cause
behind a refusal, which the gateway writes today. The adapter writes that log,
because only it sees the service's error.

One order differs from today: a gateway without conversations will refuse a
malformed chat id as a bad request, before it says that it has none.

## Checks

| Rule | Check |
| --- | --- |
| SESSAREA-001, 002, 005 | `crates/nessa-gateway-sessions/tests/upkeep.rs`, tests named `spec_sessarea_<number>_<scenario>` |
| SESSAREA-003 | the same file for the handlers, `tests/upkeep_contract.rs` and `src/conversation_service/upkeep.rs` for the service |
| SESSAREA-004 | `tests/upkeep_contract.rs` |
| SESSAREA-006 | `crates/nessa-conversation/tests/conversation/refused_command.rs`, `mutation_commands.rs`, `crates/nessa-gateway/tests/conversation/gateway_refusals.rs` |

## Adversarial review

An authority review and an adversarial review, 2026-12-23, found no case where
"nothing happened" is said falsely. They found that a deletion whose first write
is not answered had no test, that no test showed work being done as the person
the door names, a second word for an action the policy already names, and two
sentences here that claimed too much. All are fixed.
