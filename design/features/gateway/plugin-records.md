# A plugin keeps records, and agents in its chats write to them

## User intent

A plugin needs somewhere to keep what it shows. Its page saves data, an agent
working in the plugin's own project adds to it, and the page shows what
arrived. The first use is Experiments: a list of experiments, each filled in by
an agent while it runs. The primitive knows nothing about experiments.

Sources:

- [Plugins keep records (#2472)](https://github.com/nessalabs/nessa-agent/issues/2472)
- [Plugin primitives for Nessa](https://claude.ai/artifact/3HWZgws2fRbDoWLNrAXE21)
- [Plugins](plugins.md) and [plugin pages in panes](../desktop/app-panes.md)
- Saurav, 2026-12-22: "do not think in terms of concrete features, but think in
  terms of primitives, like what core primitives are missing [...] and how we
  can make them composable".

## Observations and assumptions

- A record is a key, one JSON value, a revision and its writer. The key is one
  to 16 segments of `[A-Za-z0-9._-]` joined by `/`, at most 256 bytes, so a
  prefix such as `experiments/` names a collection. There is no collection to
  make or delete.
- One counter per app numbers every change (`revision`), so revisions order all
  of an app's records and one number answers "what changed since".
- Records live in the installed-app store, in rows that refer to the installed
  row. Removing the app removes them in the same write; an update keeps the
  row, so it keeps them. Rejected: a store of their own, which an uninstall
  could half finish.
- A list answers records in revision order after a cursor. The cursor holds the
  revision reached and how many deletions there had been. A deletion leaves no
  row behind, so a cursor from before one starts again and says so (`restarted`).
  The count begins at a random number, so a cursor from before a reinstall starts again too.
  Rejected: a row kept for each deleted record, which needs its own limit and
  its own clean-up.
- A caller that wants changes as they happen follows them (`records.follow`,
  [FOLLOW-042](following.md)), over the same read as the list: the place it goes on from is
  the list's cursor.
- A write may expect the record to be absent or at a revision. A write that
  expects nothing replaces what is there. A lost answer is settled by reading
  the record; no request id is kept.
- Values are carried as JSON text (`json`), checked to parse. At most 24 KiB, so
  one write fits a 64 KiB frame when every character is escaped once. An app
  keeps at most 2,000 records and 16 MiB. A list page carries at most 56 KiB as it
  is sent and 100 records, so its work is at most
  one pass over the 2,000 an app may keep, and every other call is O(log records).
- The page's calls are app session methods admitted by Cedar `app_call.right`
  on `records.read` or `records.change` ([rights by group](plugin-rights.md)). The
  agents' tools are admitted by the conversation policy, `app.records.read` and
  `app.records.change`, on facts it is given: the app the chat was
  made for and what that app holds now. A turn the app started, one the owner started and one another agent in the
  project woke may all use them, since a run that waits is woken to report; a
  turn a guest started may not. A turn another gateway sent under a Drive grant acts as the
  owner, as it does for the agent's other tools, within that grant's own tool rules.
- A chat a plugin starts outside its own project is not made for it, so its
  agent reaches no records.
- A plugin that works in all of a person's chats
  ([full chat access](plugin-chat-access.md)) can steer the person's own running
  turn in another plugin's project, and that turn may read and write the other
  plugin's records: it is still the person's turn. A message the plugin sends
  there itself starts a turn that may not.
- Reading and writing leave their evidence on the record: its writer and
  revision. A deletion leaves nothing, so it is written to the apps audit before
  it happens and again with its outcome. A refused call is journalled as any
  refused app call or agent tool is.

| Order | Result |
| --- | --- |
| Two writers expect the same revision | The first lands; the second is refused `revision_moved` with the revision held now |
| A write lands while a list is being paged | The record is on a later page, once |
| A deletion lands while a list is being paged | The next page starts again and says so |
| The app is uninstalled while an agent works | The write is refused; nothing is kept |
| The person turns `records.change` off | The page's credential is reissued without it and the agents' next call is refused; a call already admitted may still land. Records are kept, and are there when it is turned on again |

## Requirements

- **PLUGREC-001**: A write takes the app's next revision when what it expects holds, and is otherwise refused with nothing changed. A revision is never used twice, and the app's count and bytes always equal its records'. `[provable]`
- **PLUGREC-002**: A cursor continues only when no record was deleted and the app was not installed again since it was given, or it had reached nothing yet; otherwise the list restarts. `[provable]`
- **PLUGREC-003**: An app's page lists, reads, writes and deletes its own app's records while the person leaves `records.change` on, and only lists and reads them with `records.read`, and no other app's. Without it every record method is refused.
  Required scenarios: page-writes-and-lists, records-off-refused, other-app-sees-nothing
- **PLUGREC-004**: An invalid key or prefix, a value that is not JSON or is too large, and a write past the app's count or bytes are each refused with nothing stored.
  Required scenarios: invalid-refused, full-refused
- **PLUGREC-005**: Records survive a restart and an update, and go with the app at uninstall, so a reinstall starts with none.
  Required scenarios: kept-over-update, gone-with-app
- **PLUGREC-006**: An agent in a chat made for the app lists, reads and writes that app's records with `list_records`, `read_record` and `write_record`, and each record it writes names that chat. In any other chat, in a turn a guest started, and while the right a tool needs is off, it is refused.
  Required scenarios: agent-writes-for-its-app, other-chat-refused, guest-turn-refused, agent-refused-when-off
- **PLUGREC-007**: Each deletion is in the apps audit before it happens and with its outcome, naming the key, the revision and the app; a deletion that cannot be recorded does not happen.
  Required scenarios: delete-audited, delete-without-audit-refused
- **PLUGREC-008**: A mounted page keeps a record and sees one an agent in its project wrote, without asking the person again.
  Required scenarios: page-sees-agents-record

## Verification

- PLUGREC-001, 002: `proof_plugrec_*` in `crates/nessa-apps-core/src/record_proofs.rs`.
- PLUGREC-003: `spec_plugrec_003_*` in `crates/nessa-gateway-work/tests/records.rs`, and the `records.*` rows of `crates/nessa-auth/src/adapters/cedar/policy_table_tests.rs`.
- PLUGREC-004, 005: `spec_plugrec_004_*`, `spec_plugrec_005_*` in `crates/nessa-app-package/tests/records.rs`; the frame sizes in `crates/nessa-gateway-work/tests/records.rs`.
- PLUGREC-006: `spec_plugrec_006_*` in `crates/nessa-conversation-stores/tests/conversation/access_policy.rs` (every subject, chat and holding), `agent_tools.rs` beside it (admission and its audit), and `crates/nessa-server/tests/composition/record_tools.rs` (what the tools answer).
- PLUGREC-007: `spec_plugrec_007_*` in `crates/nessa-gateway-work/tests/records.rs`.
- PLUGREC-008: `verification/eval/desktop/stories/app-frame-records.ts`.
