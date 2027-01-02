# Feature: A store that had one fault works again

## User intent

Saurav, 2027-01-02, on the findings of the threading audit: "lets batch these things in
related issues". This is the batch about the stores that hold chats and what belongs to
them. One bad entry kept Nessa from starting, and one failed write or one crash inside a
call kept a store shut until Nessa was started again.

Issue: [#3520](https://github.com/nessalabs/nessa-agent/issues/3520).

## The one idea

A fault belongs to what it happened to: one call, one entry, one connection. A store holds
on to it no longer than that. What is on the disk decides what holds, so a store that is
not sure of its memory reads the disk again before it answers.

Three things do not change:

- Nothing is dropped, rewritten or started over to get going again. What can't be read stays as it is.
- A store that can't be read at all still refuses, with its reason.
- A gateway that a newer one replaced stays refused.

## Rules

- **STOREREC-001**: A saved background task that can't be read stays as it is stored and keeps nothing else from working. Nessa starts, counts such entries in its log and resumes the others. The chat it belongs to opens, and its tool row says the saved task can't be read. Reading, changing or starting that task again is refused. It keeps its place among the running tasks if it held one, and then its chat can't be deleted, as for any task whose end is not known. Otherwise it goes when its chat is deleted, and the record of the deletion says it could not be read.
  Required scenarios: one-unreadable-entry-keeps-neither-the-store-nor-the-others-shut, an-entry-that-disagrees-with-its-index-is-kept-and-not-resumed, an-unreadable-entry-keeps-its-place-and-goes-only-with-its-chat, a-chat-opens-and-says-its-task-can-not-be-read, nessa-starts-beside-an-unreadable-background-task
- **STOREREC-002**: When the sign-in journal can't be written, that one change is refused. The next call reads the journal again and goes by what is in it, so a write that did land counts and one that did not is gone. While the journal can't be read, sign-in is refused and the journal is left alone. A crash inside one call is treated the same. A gateway replaced by a newer one stays refused.
  Required scenarios: a-failed-write-is-refused-and-the-next-call-reads-the-journal-again, a-write-that-was-kept-although-it-answered-failure-is-found-again, sign-in-stays-off-while-the-journal-can-not-be-read, a-panic-inside-one-call-does-not-turn-sign-in-off
- **STOREREC-003**: A crash while reading a chat's records, the list of chats or an attachment fails that one read. Later reads work, and stopping still reports the crash.
  Required scenarios: a-panicked-read-fails-alone
- **STOREREC-004**: When the store of chat records stops after a fault, the next call closes it, opens the same file again and goes on, for a chat that was already open too. A write that had landed is found and not repeated. A write or a reset whose end the store could not tell is settled the same way. Calls at the same time share one try. A store that failed while closing may let go of its file a moment later, so a file in use is tried again for up to a second. A file that still can't be opened, or is gone or empty, is refused with its reason and left as it is, and the next call tries again. A store that was shut down, or that a newer gateway took over, is not opened again.
  Required scenarios: the-records-work-again-after-a-fault-that-stopped-them, a-record-file-that-is-gone-is-not-started-over, a-write-that-landed-is-not-repeated-and-one-try-serves-all, a-dropped-wait-or-a-shutdown-leaves-one-owner-of-the-file, a-file-that-stays-bad-is-refused-at-once-each-time, a-reset-whose-end-is-not-known-does-not-keep-its-chat-shut, a-replaced-gateway-does-not-open-the-store-again, a-store-that-closes-late-and-broken-is-opened-again
- **STOREREC-005**: An operation on the list of chats waits for the link between a person and their linked computers only when that link may have changed: after the saved enrollments changed, when a credential expires, and after a try that failed. Otherwise it takes no turn at the file of grants.
  Required scenarios: a-chat-operation-asks-for-links-only-when-they-are-owed
- **STOREREC-006**: Saving to a chat's record file asks the system to push the save through the drive's own cache before it counts as saved, as the small stores and the list of chats already do. It costs a few milliseconds a save on a Mac. Whether a drive obeys was not tried with a real power cut.
  Required scenarios: each-save-is-asked-through-the-drive-cache

The same for any small store on `nessa_data::SqliteEngine` is [DATA-004](data-crate.md).

## The record store, in order (STOREREC-004)

| What happens | What the store does |
| --- | --- |
| A call is told that the store stopped | Waits its turn, closes the old one (at most 10 s), opens the same file, and makes the call once more |
| Another call was told the same meanwhile | Finds the store already opened and uses it, or gets the same refusal. It opens nothing itself |
| The store could not tell whether a write or a reset landed | The file is opened again and the same change is made under its own id. If it had landed, the store answers with the first receipt |
| The caller stops waiting | The opening goes on to its end |
| The old one still holds the file after 10 s | The opening is refused; the next call tries again. The store never says that someone else has the chat open |
| The opening was refused before | The old one is asked to close once only. Each further try waits for that same closing, and answers at once when it is over |
| The store could not tell whether a reset landed | The same reset is asked for once more before the file is opened again |
| The file is bad, gone or empty | Refused with the reason and left alone; the next call tries again |
| Nessa shuts the store down during an opening | Waits for the opening, closes what it opened, and nothing opens after it |
| A newer gateway took the store over | Refused each time; this one can't take it back |

## Verification

- STOREREC-001: `spec_storerec_001_*` in `crates/nessa-conversation-stores/tests/conversation/background_store.rs` and `crates/nessa-conversation/tests/conversation/background_tasks.rs`; the whole start is the story `nessa-starts-beside-an-unreadable-background-task`.
- STOREREC-002: `spec_storerec_002_*` in `crates/nessa-browser-session-store/src/store/tests.rs`.
- STOREREC-003: `spec_storerec_003_*` in `crates/nessa-local-storage/src/read_workers/tests.rs`.
- STOREREC-004: `spec_storerec_004_*` in `crates/nessa-session-store/src/record/tests/reopening.rs` and `src/record_runtime.rs`.
- STOREREC-005: `spec_storerec_005_*` in `crates/nessa-server/tests/device_pairing/infrastructure/person_links.rs`.
- STOREREC-006: `spec_storerec_006_*` in `crates/nessa-session-store/src/record/tests/reopening.rs`; the library reads the effective SQLite settings back at every open.

## Not covered

- A real power cut. Nobody has tried one.
- Repair of a record store file with a bad page. Where the page belongs to one chat, reading that chat stops the store each time and the next call opens it again; where it belongs to all, the file is refused.
- A record store on a Postgres server whose tables are gone. Opening it creates them empty, as at any start. Only a file is checked first.
