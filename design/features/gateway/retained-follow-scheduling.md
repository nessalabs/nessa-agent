# Retained follow scheduling

A retained peer follows grants and copies conversations into SQLite through one writer. When a peer has quiet conversations and a warm foreground chat, readiness and bounded backfill determine when that writer sees the foreground change.

- **FOLLOW-SCHED-001** Grant control gets the first receive on every pass. With a Product view or selected LivePage, the grant receive waits at most 20 ms before the writer checks the transcript lanes. An accepted LivePage is handled before ordinary Product copies. Required scenarios: `spec_livepage_004_grant_control`, `spec_livepage_005_withdrawn_receipt`, and the selected two-window rehearsal.
- A single followed chat with an accepted, armed LivePage can wait for that worker's reply for up to 80 ms. The writer checks grant control before waiting and again before it can apply a reply. A received page wakes the writer immediately. Required scenarios: `spec_livepage_004_grant_control` and the selected idle rehearsal.
- **FOLLOW-SCHED-002** The reader reserves the standing grant socket and, while selected, the LivePage slot in the existing native Product pool. A focused Product fallback stays eligible for a socket while LivePage is being admitted. The remaining Product sockets permit seven views in stock mode or six beside the selected native lane. The writer probes quiet chat sockets briefly, yields after one bounded page and advances the order among ready chats. Required scenarios: retained two-window rehearsals with one, eight and nine follows.
- **FOLLOW-SCHED-003** Grant withdrawals retire the exact live view and apply before more transcript batches. Each complete applied grant frame gives ready chats one bounded service opportunity during sustained grant traffic. Chats without a dedicated socket still get a rotating bounded copy. Required scenarios: warmed overflow and a ready unrelated transcript during a withdrawal in the retained rehearsal.

- **FOLLOW-SCHED-004** A refused or unreachable Product view consumes at most one open attempt per scheduler pass. The requested scope waits before trying that open again, while the ordinary bounded record path can still check current access and catch up. Required scenario: the cold Product rehearsal with the admitted cache still readable after the origin refuses the view.

After the grant snapshot completes, a retained peer may have one Product view opening in the background. Its pinned handshake and first view use one of the existing view slots. A pending or cancelled attempt holds that slot until its worker exits. The grant loop continues processing withdrawals and verified LivePage replies during admission.

Only the grant loop can adopt a completed view. It rechecks the followed conversation and the saved grant revision and capabilities before adding the socket. Withdrawing the grant cancels that attempt even if the same conversation is subsequently shared again. The worker receives no cache writer. Caller cancellation still owns all physical sockets for the follow.

- **FOLLOW-SCHED-005** Selected multi-chat follow reserves one Product backfill socket alongside the grant and LivePage sockets. The transport worker fetches one bounded Head/Page result at a time. The grant writer checks the exact current grant revision, scope and checkpoint before passing validated records to the existing fenced SQLite transaction. Both idle and complete grant dispatches advance the same worker. When selected multi-chat follow ends, the slot returns to the view pool after any pending worker closes. Required scenarios are the Product backfill grant and checkpoint regressions and the last-ranked retained view rehearsal with eight and nine grants.

A failed or canceled Product backfill returns its exact pending view to the ready set before a later attempt. The initial grant snapshot uses the grant cursor’s bootstrap copy. If that copy fails, the prior cursor replays the addition while applicable withdrawals stand. The 64-note workload updates an already retained transcript.
## Grants received after initial sync

**FOLLOW-SCHED-006** A newly shared transcript uses the existing bounded
Product worker after a native peer has synced. The grant writer stays available
for grant control, selected LivePage replies and ready Product fallback while the worker
fetches its one page. Its socket counts against the same pool when LivePage is absent. The
`warm_grant_uses_a_product_slot_returned_by_an_existing_view` scenario fills
the pool with the grant socket and seven Product views before sharing the new chat.
The standalone reader services ready views between its record pages. The grant cursor marks the last
complete frame whose copies reached their heads. The record checkpoint marks
the prefix already copied for each conversation. The Product grant subscription
sends its frames from the opening cursor, or sends a replacement snapshot.
The origin identifies a grant revision with its journal sequence. A matching
nonzero revision, capabilities and stream incarnation can carry a copy forward
when successive frames repeat that grant.

| Current state | Input | Effects | Next state | Check |
|---|---|---|---|---|
| Following | Complete grant frame | Apply withdrawals. Hold the frame and its remaining copies in memory. Pause other lanes for changed grants until their rows are current. | Copying or following when there are no copies | `a_ready_chat_copies_before_a_newly_shared_history_finishes` |
| Copying | Next scheduler pass | Check grant control and service ready unrelated chats. An accepted record receipt can apply one page after the writer checks the staged grant and saved checkpoint. | Copying if records remain | `a_ready_chat_copies_before_a_newly_shared_history_finishes` |
| Copying | Final copy reaches head | Store the completed frame's grant rows and cursor together. | Following | `a_ready_chat_copies_before_a_newly_shared_history_finishes` |
| Copying | Complete newer frame | Apply its withdrawals, including any partial transcript without a grant row. Carry in-flight and completed copies forward for the same grant revision and capabilities in the same incarnation. Start new work when its grant changes. | Copying or following | `a_newer_grant_frame_removes_a_partial_history_before_copying_the_next` |
| Copying | Disconnect or stop | Drop the in-memory frame. The saved grant cursor and retained record checkpoints are available on reconnect. | Following after a new subscription | `interrupted_grant_copy_reuses_the_saved_record_prefix_and_grant_cursor` |
