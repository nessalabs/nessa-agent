# What a chat's view shows

This page is the owner of what `conversation.followView` tells of a chat and how the
window and the panel show it. How a follow starts, goes on after a cut and ends is
in [following](../../design/features/gateway/following.md), and what each read of
a view does is on [its page](../state/services/gateway/follow-view.md).
[Committed change watches](committed-change-watches.md) own the notices that wake a
follow; the [transcript fold](transcript-fold.md) owns the one `Projection`.

## A bounded picture, not records

Every frame holds the same bounded view that `conversation.read` returns, built by the
same function. `cursor` is `{incarnation, position}`, the saved position the fold had
reached. The desktop is TypeScript and must not keep a second fold, so it is told
views and not records. A linked device's copy of the records is a read of its own
(`conversation.recordsHead`, `recordsPage`), which a moved cursor wakes
([read-only sync example](read-only-sync-example.md#following-a-conversation)).

The desktop shows the view's own `truncated` and `transcriptState` (`history` on its
transcript). It does not page records to reconstruct older text, and a turn the view left
out does not hide the turns the view did draw. A `partial` transcript is an unfinished
fact at a confirmed head, which reading again does not change, so only a `stale` one is
read on.

A view stays a full replacement on every change. A measured run over a slow link, with a
150 ms round trip and 1.6 Mbps, had a largest frame of 2067 bytes without history and
8780 bytes after twelve turns, far under the 64 KiB a frame may have. A later reading
near that bound is what would justify telling only what changed.

### A follower opens nothing

`conversation.read` opens a conversation whose agent is not live, so its view
can say what the agent can do. When that opening is refused because this
gateway, as configured now, does not offer the conversation's saved selection
(`refuses_selection_here` on `ConversationError`: an older build placed it on
another machine; its agent is no longer configured here; the catalog no
longer lists its agent, its model, or that
approval mode for the model; the provider no longer offers the model; or the
agent cannot be built from this gateway's configuration, such as a missing
workspace or command, which composition reports as `ModelUnavailable`), the
read answers the same unopened fold described below, and a send is still
refused with that reason. Every other refusal still refuses the read,
including a retirement that lands between that check and the agent's start,
which the next read then answers unopened. The
gateway answers a view whose selection its agents listing does not describe
as a passive view: no `runtime`, every approval mode offered, the saved
selection kept. With no
listing at all, a local read is `unavailable` and a shared transcript is still
answered passive. A follow reads with
`ReadOpening::LiveOnly` instead: when no agent is live or opening, the view is
the committed records folded with no agent (`read_unopened`), read-only, its
lifecycle `absent`, nothing awaiting an answer. Otherwise a close or a desktop
stop, which publishes the slot let go, would wake every follower into a read
that starts the agent again at once. A send opens the agent, and its
publish wakes the view. A fresh fold numbers its revision anew, and every
read is stamped with the gateway's time (`serverNowMs`), so the comparison that
keeps an unchanged view from being sent leaves both out. Nor does a follower recover an unfinished approval-mode change,
which stops and starts the agent: it shows the change pending and leaves
recovery to `conversation.read` or a send.

An authenticated peer gateway follows an origin conversation through its
paired-read grant for that exact receiver and conversation. The
view comes from the committed history and carries no agent controls or live
overlay. The peer keeps its own gateway identity. Before offering the
projected frame, the gateway rechecks the authenticated session and requires
the same receiver binding, grant revision and conversation owner. A replacement
grant cannot publish a read started under an earlier grant.

### Live overlay

A view is the committed fold plus live facts that are not records: the
agent's lifecycle and capabilities, which permission asks the agent still
waits on, the title (from the summary store), the approval-mode change in
progress, and MCP App reviews. The conversation service owns
`LiveChanges`, one signal per conversation somebody follows, and publishes it
where those facts change: an agent
opening finished or failed, a slot let go, a summary written, a mode change
started or finished, and every change to an App's pending reviews. A
follow reads again on it, and an unchanged view is not told. The
signal is keyed by conversation, so a change to one wakes only its own
followers; an entry goes once nobody follows it.

### Where reads are admitted

A paired device's follow is admitted on `sessions.history`, the grant pairing mints, or on
`sessions.read` when that credential still holds it. Which conversation it may follow is
the share check (`admit_conversation`), asked before and again after each read, so a
replaced grant publishes nothing read under the earlier one
([read grants](read-grants.md)).

Ordinary peek requests and a follow's admission use the same paired-read
credential admission helper. Ordinary requests ask it after owner-phone purpose
admission and before falling back to the manifest grant; a follow's admission
asks it after refreshing the session. This helper proves only the credential's
published paired-read grant, with the existing write-grant fallback. It grants no
target access: peek still asks current target Read admission and owner-phone Act
admission, while an explicit stop still asks the paired Drive action on that
target. An unpaired request keeps its manifest grant, and administrative methods
are outside this paired-read exception. This splits credential and target facts
between their existing owners rather than introducing a second grant evaluator.

## Orders of the server

The tests are in `crates/nessa-gateway/tests/product/socket/`.

| State and input | Result | Test |
|---|---|---|
| A long history, after a start | Told in bounded parts that only go forward | `a_long_history_is_read_in_bounded_parts_and_only_forward` |
| A commit after the first view | One new view | `a_commit_after_the_first_view_is_told` |
| Follows opened while turns run | The last view shows the last commit; cursors only move forward | `follows_opened_while_turns_run_miss_no_commit` |
| A wake that changes nothing a person sees | No frame | `a_view_is_told_whole_and_then_only_when_it_changes` |
| A view the writer does not take in time | The follow ends with `again`; the socket stays; coming back gets the newest view | `a_view_not_taken_in_time_ends_the_follow_to_come_back`, `a_slow_caller_that_comes_back_gets_the_newest_view` |
| One socket's writer stalled | Commits finish and another socket's views arrive | `one_stalled_socket_delays_no_commit_and_no_other_follow` |
| Live views and a cold full replay | The same view | `live_frames_and_a_cold_full_replay_build_the_same_view` |
| The grant is revoked between reads, or while a read waits for capacity | Ended for good before the read | `a_revoked_grant_ends_the_follow_before_the_next_read`, `a_grant_revoked_while_a_read_waits_for_capacity_ends_it_before_the_read` |
| The conversation is deleted | Ended for good with `conversation_deleted` | `deleting_the_conversation_ends_its_follow` |
| An answer not written by its deadline | The socket closes, so no client is left with a follow it does not know of | `an_answer_not_written_by_its_deadline_closes_the_socket` |
| A pending approval request changes the overlay; later the agent confirms the configuration | The pending view keeps the committed preset and cursor. The confirmed one has the new preset and a later cursor | `an_overlay_change_without_a_commit_is_delivered`, `a_confirmed_mode_change_is_delivered_with_its_committed_cursor` |
| The socket closes | Every follow ends and every watch is dropped | `closing_the_socket_drops_every_follow` |
| A followed conversation is closed or stopped | The same history, read-only, lifecycle `absent`; the agent is not opened again until a send opens it | `a_closed_conversation_is_shown_let_go_and_not_opened_again` |
| A followed conversation has an unfinished approval-mode change | Shown pending; recovery is not run and the agent is not opened | `a_pending_mode_change_is_shown_not_recovered_by_a_follower` |
| The agent's opening fails while a follower waits on it | The follower is shown the committed history, read-only; `conversation.read` and a send report the failure | `a_failed_opening_holding_its_slot_is_read_by_a_follower_as_its_history` (`tests/conversation/desktop_stop.rs`) |
| A caller that may not read | Ended for good, and no watch is kept | `a_view_the_caller_may_not_read_ends_refused_and_keeps_no_watch` |
| An enrolled peer follows one granted conversation and one ungranted, then the owner withdraws the grant | Read-only committed progress of the granted one. The other, and the granted one after the withdrawal, are refused | `enrolled_peer_product_view_follows_only_its_current_grant` |

### The lists of a paired device

The chat list is followed with `conversation.followList`: FOLLOW-030 and FOLLOW-031 in
[following](../../design/features/gateway/following.md), and [its page](../state/services/gateway/follow-list.md).

| Row | State and input | Result | Test |
|---|---|---|---|
| L6 | A paired device lists or follows with only the pairing read grant; newer ungranted rows exceed the list bound | SQL narrows before sorting, limiting and completeness; Cedar admits the catalogue and each returned candidate; the result and its scoped catalogue head share one metadata snapshot | `paired_lists_filter_before_the_bound`; `paired_lists_start_empty_without_grants` |
| L7 | A paired list longer than one frame; an ungranted catalogue change wakes the source, then a granted row is archived | The unrelated change tells nothing; the archive tells that one row as removed. A device's place also names the grants it holds, so a change of grants is a fresh start | `a_long_paired_list_ignores_ungranted_wakes` |
| L8 | A paired list waits for its turn to read, and its credential loses access meanwhile | Access is asked again once it has its turn: the follow ends refused and no row is told. That a follow leaves nothing behind when its connection ends is FOLLOW-020 | `a_paired_list_asks_for_access_again_after_waiting_for_its_turn` |
| L9 | A paired list captures its head; another metadata connection commits a summary before the list reads its rows | Head and rows remain from the first snapshot; a later list observes the new head and row together | `a_paired_list_reads_its_head_and_rows_from_one_snapshot` |
| L10 | Catalogue admission succeeds but the configured policy denies or cannot decide a returned candidate | The follow ends with `again`, without a row or a place; no partial disclosure from an inconsistent index | `a_paired_list_uses_the_configured_read_policy` |
| L11 | A paired observation spans a page boundary while ungranted rows change | Keep the existing scoped cursor, return each granted identity once, and finish without exposing ungranted rows | `a_paired_list_observation_keeps_its_scoped_cursor` |
| L12 | A list or observation reaches a gateway with no conversation service | Ask catalogue policy before exposing service availability: a peer remains forbidden, while an admitted device receives conversations_not_configured | `a_paired_list_admits_its_scope_before_service_availability` |
| L13 | Seeded mock-agent socket runs mix hidden summary writes, omitted-row R1→R2→R3 replacement, revoke/regrant, archive/restore, running turns and reconnects; repeat at raised counts | The rows the client holds after folding each pass match the granted rows, ungranted activity stays quiet, former-receiver heads stop at replacement, running settles, and reconnect releases watches/capacity | `paired_catalogue_seeded_mock_agent_stress_seed_1`, `_seed_7`, `_seed_41` run fresh fixtures independently under the existing test scheduler; `paired_catalogue_seeded_mock_agent_stress_under_load` retains eight cycles in one fixture (socket coverage; L14 adds the canonical stress step through a native client) |
| L13a | A completed turn's reply-summary publication is held while its idle list frame is delivered; then the summary is released before a hidden write | Transcript completion and the first idle frame do not finish the stress turn: validate each frame until the exact final reply preview is present with `running=false`. The later hidden write leaves the paired head unchanged and the follow quiet | `an_idle_list_before_the_reply_summary_does_not_finish_the_stress_turn` |
| L14 | A real native-client product child lists and follows through the pinned paired listener while hidden rows exceed the list bound; repeat replacement, restore, revoke and archive cycles | List/read/observe expose exactly granted active identities; hidden updates and R2→R3 stay quiet; R1→R2, restore, revoke and archive each publish one frame that leaves the held rows equal to the granted ones; a fresh child catches up | `native_paired_catalogue_stress` (canonical conversation stress invokes this exact test with default and raised cycle counts) |
| L15 | After a paired list was told, its journal head can't be read and a summary changes | The change leads to a fresh read; the follow ends with `again`, tells no row, and the connection stays | `a_paired_list_ends_with_storage_failure_after_its_initial_read` |

The L13 fixtures emit test progress directly to stderr, outside libtest's
per-test output capture: seed, elapsed milliseconds, static phase, and a row,
step, cycle, or page ordinal. Setup checkpoints count synthetic rows without
printing row identities, messages, cursors, or credentials. A returned-seed
checkpoint follows return from that seed future; neither it nor a test-body
checkpoint proves background-worker or Tokio-runtime shutdown. These
checkpoints distinguish an incomplete run from an assertion failure without
changing its deadlines or assertions.


Desktop rows (`src/desktop/workspace/adapters/gateway/gateway-source.test.ts`;
the test names begin with the row id). The adapter follows only: it sends
no `conversation.read` or `conversation.list`, and the `GatewayClient` type it
asks of the client does not offer them.

| Row | State and input | Result |
|---|---|---|
| D1 | First listener | One follow of the list; nothing asked on a timer |
| D2 | A followed conversation's frames | A frame a person would see differently is the next transcript, whatever its revision (a title, a permission ask, an app's review change without it); one that differs only in its revision or `serverNowMs` is the same transcript |
| D3 | The gateway ends a view, or the list, for now | The client opens it again by itself after a pause. No gap, and no step back: a view of part of the history waits for the whole one |
| D4 | A view refused as not found or deleted | The session is taken out; a deletion is also forgotten by the window's MCP Apps. It is not followed again |
| D5 | The connection is lost, then back | The client follows on by itself; back, one resync. A chat opened meanwhile is said unavailable at once |
| D6 | News of the list | `@nessa/client` holds the rows and hands over the whole list, so every list applied is the membership; a later start is given in one piece, so the list held stays until then; nothing walks `conversation.observe` |
| D7 | Opening past the 8 chats the window keeps followed | The least recently opened (by `transcript`, `send` or `appCall`; a frame does not count) is let go, its last frame dropped, its summary said from its row; opened again it is followed again. The one the window holds off screen (`keepFollowing`, a voice call's chat) is passed over, and followed again at once if it had been let go |
| D9 | The follow of the list waits or is refused | A gap. The client comes back from a wait by itself, a refusal is followed again on the retry clock; the first whole list resyncs once |
| D10 | A view refused for good for another reason, or one the client could not read | Let go with a warning: no retry, no gap; asked again it follows again |
| D11 | An MCP App's call in a conversation | That conversation followed (not one taken out); it stays followed after the call |
| D12 | An answer taken | No read is sent; the next frame carries the conversation |
| D13 | A view that comes after its session was taken out | Applies nothing |
| D14 | `transcript`, `appCall` and the retry clock at once | One follow |
| D17 | The last listener leaves | What is followed is let go, and followed again with the next listener |
| D18 | Lists that come while an earlier one waits in the list's turn | Only the newest is applied |
| D20 | `transcript` of a conversation followed | The view held; no second follow |
| D21 | An answer in a conversation let go past the limit | Followed again before the answer is sent |
| D22 | `dispose` | Every follow stopped; nothing applies after |
| D23 | A conversation let go while its open is on its way, then opened again | One follow of it is left |
| D24 | The last listener leaves while the list or a conversation is opening, and one comes back before it is answered (StrictMode) | Both are opened again, and a transcript waiting for a view is answered by the new one; an index call that awaited the old list open is refused `unavailable` and asked again |

Conversation panel rows (`src/conversation/adapters/gateway/effects.test.ts`,
`adapters/store/slice.test.ts` and `adapters/store/follow-replacement.test.ts`; the test names begin with the row id).
The tab on screen follows its conversation through `ConversationEffects.follow`;
the panel's poller is gone, and nothing it does asks on a timer while a view
is followed.

| Row | State and input | Result |
|---|---|---|
| P1 | The gateway ends the view for now | The client follows on by itself; said only when the gateway gave a reason or there is no view yet |
| P3 | Refused | The tab keeps its view and shows the read failure; followed again after `FOLLOW_RETRY_MS`, except for a deleted conversation |
| P4 | A view that comes after its follow was stopped or replaced | Applies nothing (`readRequest`) |
| P5 | A command answered (send, control, stop) | A followed tab is followed again, so its next view is read after the answer; a tab not on screen is read once and left unfollowed |
| P6 | A frame identical to the last one this follow applied | Not applied again, so what is on screen keeps its references; any other frame applies, whatever its revision |
| P7 | The tab switched, closed or unmounted | Its follow stopped; nothing it says applies after |
| P8 | A tab followed while its after-command single read is on its way (switched to before its first frame) | The single read is stopped by the follow that replaces it, and settles, so the command it was reading for finishes; the store is the one place a tab's follow is replaced, a single read included, and the effects stop a follow only by its own function |

### Panel Messages list — issue 722

The Messages list follows the two explicit catalogue classifications through
`ConversationEffects.followList(archived, follower)`, one follow for each: an active and an archived list on the existing connection.
The panel does not infer archive status from a row missing from the active list.
The history slice owns one paired follow per dependency scope, closes it when the
Messages list leaves, and gives every replacement a fresh request identity.
Aborting a follow is all its cleanup.

The first publication waits for both lists. Later each half replaces its own
facts while retaining the other half. Those halves are separate bounded reads,
not an atomic catalogue snapshot: an archive may temporarily occur in both
halves, or neither. Explicit archived evidence excludes a held tab; omitted rows
are not a tombstone. Incompleteness stays visible. An incomplete archived frame
retains known archived identities unless an explicit active row says otherwise;
identities explicitly named in the current archived frame remain excluded.
A failed half retains its last facts and a stale-list notice, even while the
other half updates. Neither success in the other half nor omission clears it.
Commands restart the pair after their answer (including a lost answer), so frames
read before an archive, undo or delete cannot replace their local evidence.
One-shot list reads remain available while no Messages follow is held; their late
answers cannot replace a held follow. No open follow asks on a timer.

Panel list rows (`adapters/store/history-follow.test.ts`,
`adapters/gateway/list-follow.test.ts`, and `ui/conversation-list.test.ts`).

| Row | State and input | Result |
|---|---|---|
| PL1 | Only one initial list has arrived, in either order | No half-list publication; both initial frames publish rows and explicit archived identities |
| PL2 | An external create, archive, unarchive or delete changes one half | Replace only that half, retaining the other; archived identities are explicit, not inferred from missing active rows |
| PL3 | One half fails, before or after its first frame | Retain published facts; show its typed stale failure; a successful other half does not clear it; a frame from the failed half clears that failure |
| PL4 | The Messages list is mounted twice, replaced or leaves while an open is not answered | One paired owner; stop aborts each follow; what a stopped one still hears/errors apply nothing |
| PL5 | A one-shot list began before a follow, or answers while one is held | Its answer/failure cannot replace the follow; a later one-shot after unmount is allowed |
| PL6 | Archive, undo or delete answers, or its answer is lost | The held pair is restarted with a fresh identity; old frames cannot erase local archive/delete evidence; its original UI cleanup still closes the restarted pair |
| PL7 | Gateway reconnect or session availability changes | Replace the pair; the prior scope's cleanup and callbacks cannot stop or update the new one |
| PL8 | A follow of a list waits or is refused | A wait is told as a failure and the client comes back from it by itself, from its place; a refusal is told in the panel's words and followed again at the existing retry pace |
| PL9 | An archived list is incomplete | Keep explicit known archived identities not contradicted by an active row; current explicit archived rows stay excluded; completeness remains false |
| PL10 | One-shot reads or a failed half coexist with local archive/delete/undo evidence | The list projection retains leaving/deleted identities and action ordering; recovery publishes only under the current pair identity |

The rows of #248 and #419 that do not depend on a timer read keep their ids
(connection C, writes W, refusals F, connect rules S); the poll-cadence rows
(round counts, read pacing, foreground polling of #532) went with the poller.
`W6` gained a case: a list frame that arrives while an archive is on its way
may have been read before it, and does not list the archived session again.

A changed preset intent notifies live followers after its exact durable admission and
before calling the native harness. While that call is held, followers retain
the committed preset and cursor and show the pending request. The native
acknowledgement then records its SDK configuration fact and advances the cursor.
`an_overlay_change_without_a_commit_is_delivered` and
`a_confirmed_mode_change_is_delivered_with_its_committed_cursor` exercise these separately through a held public preset call and a completed
call; raw metadata writes do not impersonate the service notification owner.
An unchanged preset keeps the same owner, committed cursor and capabilities
without a transient pending overlay or a native setting call.
