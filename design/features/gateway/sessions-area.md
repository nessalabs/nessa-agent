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
- The conversation service says why it refused, not whether it had begun. Which
  refusals can only come before the first write was read from its code, and
  the shared test runs against the service itself. Every other refusal is
  "unknown", also when nothing happened.
- Deleting writes a mark first and cleans up after. Once the mark is there the
  service wraps every failure as an unfinished deletion, so not found, a reused
  request and a bad request can only come before it.
- The answer's `applied` says whether this request changed something. The
  refusal's `applied` says whether a failed one may have. They are two facts.
- Nothing here is reached by a person yet. The gateway keeps answering these
  methods itself until this area is set up in its place, and the real door
  arrives with that change.

## Requirements

- **SESSAREA-001**: A change to a chat asks the door once, for this caller, chat and request, before anything is tried. A door that stays shut is told as it says, nothing is tried, and the refusal says that nothing happened.
  Required scenarios: asked-once, shut, erase-is-asked-as-erase
- **SESSAREA-002**: A chat id that is none is refused before the door. Anything else wrong with the request is told only to someone the door let in.
  Required scenarios: bad-id, bad-title-inside, bad-title-outside
- **SESSAREA-003**: A failed change says that nothing happened only when it was refused before its first write. A write that did not answer, a deletion left unfinished and work that broke are unknown.
  Required scenarios: lost-answer, write-fails, work-breaks, deletion-unfinished
- **SESSAREA-004**: Renaming, archiving, unarchiving and deleting a chat do the same through the stand-in and through the conversation service: a repeat changes nothing, a chat nothing was said in stays unlisted, a deleted chat refuses every change, the request that deleted a chat is known again, and nobody changes a chat that isn't theirs.
  Required scenarios: contract-on-the-stand-in, contract-on-the-service
- **SESSAREA-005**: A deletion keeps the chat's files unless the request says to delete them.
  Required scenarios: not-said, said-no, said-yes

## Plan

- `door.rs`: `ChatDoor`. It answers `Opened`, the chat and who acts on it. Each
  port of the area takes an `Opened`, so a handler can't leave the door out.
- `upkeep`: `ChatUpkeep` (rename, archive, delete), `UpkeepArea` with its
  handlers. Further groups follow the same shape: creating, sending, reviewing,
  sharing, moving, ending, reading, tools.
- `conversation_service`: the only folder that knows `ConversationService`. One
  public method of the service per call, and what a refusal of it means.
- `contract_tests.rs` and `stand_ins`, behind `contract-tests`, as in
  [shared port tests](../../../docs/design/port-tests.md).
- One call is one question to the door and one to the port, O(1) here.

Left for the change that sets the area up: the real door with the shared test it
must pass, the log of every cause behind a refusal, which the gateway writes
today, and a conversation run that uses the four methods.

## Checks

| Rule | Check |
| --- | --- |
| SESSAREA-001 | `crates/nessa-gateway-sessions/tests/upkeep.rs`: `the_door_is_asked_once_about_the_person_connected`, `a_shut_door_is_told_as_it_is_and_nothing_is_tried` |
| SESSAREA-002 | the same file: `an_id_that_is_none_is_refused_before_the_door`, `a_title_that_is_none_is_told_only_to_someone_let_in` |
| SESSAREA-003 | the same file: `a_lost_answer_is_told_as_unknown_whether_or_not_it_happened`; `tests/upkeep_contract.rs`: `a_write_that_did_not_answer_is_never_called_undone`, `a_delete_left_unfinished_is_never_called_undone` |
| SESSAREA-004 | `tests/upkeep_contract.rs`: `the_stand_in_keeps_the_upkeep_contract`, `the_conversation_service_keeps_the_upkeep_contract` |
| SESSAREA-005 | `tests/upkeep.rs`: `a_delete_keeps_the_files_unless_told_otherwise`, `each_change_reaches_the_chat_and_answers_its_request` |

## Adversarial review

See the pull request until the first review is done.
