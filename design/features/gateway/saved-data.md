# An update keeps what is saved

## User intent

Saurav asked that Nessa stop losing chats when it updates: what an earlier build
saved is converted, not deleted, and every feature does it the same way. He
asked for the smallest set of parts that gives this.

Tables already convert ([one crate for tables](data-crate.md), DATA-002). Two
things were missing. Chat history is not a table: it is records in an event
stream, each stating the version it was written at, and a build read only its
own. And four stores were deleted whenever the version found was older than the
build's and no step started there, so forgetting a step deleted chats.

## Requirements

- **SAVED-001**: A chat record written at an earlier version that steps reach reads the same on both ways in, to continue the chat and to show it, beside records of the current version in the same chat. What is stored does not change.
  Required scenarios: an-older-record-reads-on-both-ways-in, a-current-record-meets-no-step
- **SAVED-002**: A step sees one change of a record at a time, so a record keeps how many changes it holds and their order. A record no step starts from, a newer one, one that repeats a JSON name, one larger in memory than a current record may be, or one holding a change a step refuses is another version, and none of its changes apply. When what it could not convert is a lease, the chat no longer shows an earlier lease as held.
  Required scenarios: a-record-a-step-cannot-convert-is-another-version, a-record-too-large-to-hold-is-not-converted
- **SAVED-003**: A converted record is held to every check a current one is.
  Required scenarios: a-converted-record-is-checked-like-a-current-one
- **SAVED-004**: No store is deleted or started again for its age. A schema whose steps do not chain cleanly to its current version does not open anything, fresh or old, and any store at a version no step reaches is refused with a version error without mutating or deleting the file.
  Required scenarios: upgrades-must-chain-to-the-schemas-version, an-older-unreached-store-is-refused-and-left-where-it-is
- **SAVED-005**: A chat saved at record version 5 opens, shows its history and goes on, with a save that was cut off finished first. Version 6 drops the message sent past the queue. A record that holds one, or the stop of one, is another version: no chat in the app ever saved one, and what version 6 asks of a queued turn can't be made up for it.
  Required scenarios: a-chat-saved-at-version-5-opens-shows-and-goes-on, only-a-message-sent-past-the-queue-is-refused
- **SAVED-006**: A chat saved at record version 6 reads unchanged. Version 7 also saves what a person answered to an agent's question. An answer that doesn't fit the question it answers is refused as damage. A question that closed before then says only that it closed.
  Required scenarios: what-was-answered-is-saved-and-a-closed-question-of-before-still-reads, an-answer-must-fit-the-question-it-answers
- **SAVED-007**: A chat saved at record version 7 reads unchanged. Version 8 also saves which question of an agent a message answered ([DSET-012](../agents/decision-settlement.md)). A message saved before says nothing about it.
  Required scenarios: a-message-saved-before-says-nothing-of-what-it-answered

## The two shapes

| Saved as | Converted | By |
| --- | --- | --- |
| Tables | Once, at open, in one transaction | `Upgrade` in `nessa_data::local`, `SqlStep` in `nessa_data` |
| Chat records | Each time one is read, in memory | `RecordStep` in `nessa-session-records` |

Records are converted on reading because they are not rewritten. Each one's hash,
its link to the one before it, its event ids and the positions phones follow are
made from the stored bytes. Those are checked first, on the bytes as stored, and
the conversion comes after. So there is no half-converted chat after a crash, and
SQLite and Postgres behave alike.

A phone or a read-only copy also keeps a checkpoint of the chat it has read. That is
a cache, so it has no step: after an update that changes the record version the
copy is dropped and read again from the gateway the next time it is reachable.

| Record found | Result |
| --- | --- |
| Current version | Read. No step runs. |
| Older, every step accepts | Converted, then checked and read as a current record |
| Older, a step refuses a change | Another version. Nothing of it applies. |
| Older, no step starts there | Another version |
| Newer, or no version | Another version |

A step changes only its own store or record. A change to the records does not
raise a table's version. Making a check stricter, so that a record already saved
fails it, is a change of format and needs a version and a step.

## No store starts again for its age

All four pre-launch store resets have been removed. Every launch store either
upgrades forward in place from its first kept version or refuses with a version
error without deleting or mutating the file:

| Store | First version kept |
| --- | --- |
| Chats (`metadata.sqlite3`) | 27 |
| Projects (`channels.sqlite3`) | 14 |
| Issues (`issues.sqlite3`) | 4 |
| Agent accounts (`agent-accounts.sqlite3`) | 3 |

## Plan

- [x] `records` Steps for chat records, on both ways in.
- [x] `floors` A fixed first version for each store that starts again.
- [x] `first-step` The first record step, 5 to 6, with the removal of the immediate message mode ([#2558](https://github.com/nessalabs/nessa-agent/issues/2558)).
- [x] `launch` At launch: remove the four resets, and keep one saved sample of every store so a changed table without a new version fails a test.

Not built, each with what would call for it:

- Safety copies before an upgrade: the first step after launch that drops or rewrites something a person made. A copy also keeps chats the person deleted, so it is Saurav's choice.
- One place for large files that can be local or S3: artifacts or attachments moving to S3.

## Verification

- `spec_saved_001_*` to `spec_saved_003_*`, and `spec_saved_006_*`, `spec_saved_007_*` and the refusals of SAVED-005, in `crates/nessa-session-records/src/snapshot/steps.rs`.
- `spec_saved_005_a_chat_saved_at_version_5_*` in `crates/nessa-session-store/tests/session_storage/saved_earlier.rs`, on a database an earlier build wrote.
- `crates/nessa-data/tests/open.rs`, `crates/nessa-conversation-stores/tests/conversation/schema_upgrades.rs`, `crates/nessa-issues/tests/infrastructure/store_version.rs`, and `crates/nessa-gateway-machines/src/agents/infrastructure/accounts/tests.rs` verify forward upgrades, saved-sample schema parity, and non-destructive version refusal.
