# Agent thread tools

The gateway offers `nessa-agents` beside configured MCP servers and the optional
`nessa-environments` server. It uses the existing stand-in relay and host-issued
provider-open token. Agent tools do not require SSH command configuration.

A thread is a conversation. `create_thread` creates a thread using the
ordinary creation defaults and sends it its first message, in one call (see
"Making a thread" below). A same-channel child keeps the channel start owner's
placement and current preset; agent/model choices stay with ordinary creation.
Outside a channel it starts in Ask. An asked `access` (ask, auto or full)
replaces either, and is taken only within the calling chat's access.
`send_message`
accepts plain text with `mode`: `queued` (the default) queues a turn;
`steering` uses existing steering delivery and fallback semantics; `passive`
records a RecordOnly note without starting or steering a model turn. Active
modes return an execution identity and durable command receipt; passive returns
a message identity, acceptance time and note delivery state. `subscribe` returns committed event metadata and an opaque cursor;
repeat the call with `after` to continue. With no cursor it starts from now; `replay: true` reads retained events from the
beginning. `replay` and `after` are mutually exclusive. After sending a task,
use replay when there was no prior checkpoint so a fast completion is included.
`stop_thread` stops the named execution, or captures the current active execution
when `turnId` is omitted. The application resolves the running execution from its authoritative live
snapshot, independently of the bounded message view: later Injected steering
children do not hide their running parent. Queued work requires an explicit
execution identity. A stop does not delete or close the conversation.

## Making a thread

`where` names the machine its turns run on: `here` (the default), `new`, or the id
of a cloud box the person has. Cedar's `thread.start_elsewhere` decides whether the
calling chat may, and a refusal is `place_refused` with the reason. The answer then
carries `where` with the machine, branch and folder. The rules are
[threads on other machines](../../design/features/agents/away-threads.md).

`create_thread {message, access?, agent?, model?, where?, requestId?}` is one call
with two steps, both keyed by its `requestId`:

1. Admission checks the message, then asks Cedar (`owner.start_thread`, refused by `owner.start_thread_above`)
   (`conversation.start_thread`) whether the asked access is within the
   calling chat's access as read now. A refusal is `access_above_caller` and
   makes nothing. A call whose request already made its thread is a replay:
   it asks no access question, so a person lowering the chat's access between
   a call and its retry never strands a made thread behind a refusal.
2. The SDK's spawn record makes the thread (the asked access is part of the
   request's digest), then the first message is queued under ids derived
   from the request. Whether it was taken is settled by the one owner that
   also settles the Issues lead brief, `ConversationService::settle_submission`:
   a spent request whose turn is in the thread's history was sent; one whose
   turn is not moves to the next generation (at most `LAST_FIRST_GENERATION`), which a retry reaches
   in the same order.

The answer carries `sessionId` and the first turn's `turnId`, `command`
and `reportsBack`. A thread made whose first message is not confirmed
answers `first_message_not_sent` with the `sessionId` and `requestId`; the
same call again in the same turn sends it once. The same `requestId` with
another message, or from a later turn (the SDK binds a spawn to the turn
that made it), is `request_reused`, naming the thread and whether its
first message is on record. Whether a request already made its thread is
`ConversationService::creation_spawned`: the SDK's spawn record keyed by the
creation request, the record that answers the replay. Whether its first
message is on record is read across every generation by one function,
`first_on_record`, for every conflict answer. The design and its two models are on
[create_thread's first message](../state/services/gateway/create-thread-first-message.md)
and [create_thread's access](../state/services/gateway/create-thread-access.md).

`close_thread` with no argument closes the calling thread once its turn ends.
With `sessionId` it closes a thread the caller created with `create_thread`:
the SDK's ownership record of that spawn (its `parent_session`) is the one
place that says who created it. That creator is a fact on the thread, and
Cedar's `owner.close_created` (`conversation.close_created`) decides whether
the asking turn's thread is it; any other thread is refused with
`not_your_thread`.
The close is the same mark either way: a child open now stops once its turn
ends, and one not open stays parked until a new message opens it.

`read_turn {sessionId, turnId}` reads where a saved turn's input came
from and follows it back. A message from an agent names the turn it was sent
from (`Agent(source conversation, source execution)` below), and a resumed turn
names the turn it picks up; `read_turn` follows those links, at most 8, until
an input nobody relayed. A usage-limit continuation the gateway sent is
followed back the same way, to the turn it continues. Each turn in the answer
says its `origin` (`person`, `grant`, `agent`, `resumed`, `continued`, `event`,
`app`, `internal`) and what it `said`, exactly as saved; `startedBy` names the
origin the chain starts at.

`show_view {kind, message, actions, fallback}` puts a small card in the chat:
today a message the agent wrote for somebody. A message card always has Send and
Cancel, which Nessa gives it: `actions` are for a page's buttons, and a message
that brings its own is refused. `message.sends` says that Send sends it as a text
from the person's Mac. The answer
gives `viewId` and `revision`, and `buttons`, the labels on an open message;
passing the first two back as `viewId` and `ifRevision` changes the card, or ends it with
`end: true`. A card on another
revision answers `view_changed:N`, with the revision it is at. Cedar's `view.show` admits a turn of the
owner's agents on their own live conversation, as it does for `update_plan`.
Pressing a button sends that button's `answer` as the person's next message,
with the view, its version and the button on it
([how a press is taken](../state/services/gateway/agent-view.md)). On the wire
that is `press {viewId, version, action}` on `sessions.send` and on the receipt
lookup, where it is part of what makes a repeated send the same command.
`sessions.steer` takes no press, since a press waits its turn. A press on a
version that is no longer open is `view_changed`, and one whose text is not that
button's answer is `invalid_request`; neither saves a message. The audit's
`queue_admitted` record names the pressed view, version and button beside the
person who pressed. Showing a card sends nothing and allows nothing.

`set_timer {label, seconds}` puts a timer in the chat, which is a card too: it
answers its `viewId` and `revision`, and `show_view` with `end: true` cancels it.

`show_number {value, label, period, source}` puts one number in the chat as a card
without buttons. It answers `viewId` and `revision`, which change it when passed
back. In the panel, the card of a turn's finished plan turns into that number.

`show_investigation {name, question}` starts a page that shows why something broke as
the agent finds out, and the same call with its `artifactId` changes only the parts it
gives. Nessa looks up every quote that names a file in the chat's folder before it
writes, so a quote that is not there is refused with its place. The file is an
artifact, with versions, and `read_artifact` reads it back. The rules are
[investigations](../../design/features/desktop/investigations.md). Its description is
long, so it is not loaded from the start: its name is what an agent finds it by.

Claude Code shows an agent the bare names of most tools and lets it look one up
([tool search](https://code.claude.com/docs/en/mcp#scale-with-mcp-tool-search)).
So a tool is named for what the person asks for, and `ask_owner`, `show_view`,
`set_timer`, `show_number`, `show_card` and `look_at_screen` carry `anthropic/alwaysLoad`: the agent has their
descriptions from its first message.

`read_field {}` and `type_text {text, reading, replace}` use the text field the
person was in when they held the keys to ask, and `show_card {text, at, copy}`
shows them one line beside a spot on their screen. `look_at_screen {}` takes a
picture of their screen and gives it to the agent; a spot is counted in the
newest picture, and a card with a spot is refused with `look_first` while there
is none. `moved` means that the line shows without its marks or its pointer, since something else is under one now, and
`on_panel` that one would lie on Nessa's own panel. The picture comes with `safe`, its largest part that is free of the panel.
The message says so on the wire, as `screen {app, reach, shown?}` on
`sessions.send`; it is saved nowhere. `reach` is `all` for a message sent by
holding the keys and `point` for one written in the small panel. When its turn is
given to the agent, one line just before the person's words says which of these
tools work in it, and which card an agent had on the screen as the person asked (`shown`).
Cedar's `screen.use` admits `read_field`, `type_text` and `click` only in the
owner's own turn with `all`, and `screen.point` admits `look_at_screen` and
`show_card` with either. Any other call answers `not_asked_here`. The gateway asks the connection that
sent the message (`window.screenAsked`, answered by `window.answerScreen`), and
sends it `window.screenEnded` when the turn is over, with the `askId` of a
question that turn asked with `ask_owner`. A refusal carries `error` and
`meaning`, which says what to do instead; `typing_unsure` means the words may be
there. The use record holds the app, the length and the outcome, never the text
([how typing keeps to that field](../state/services/host/type-where-asked.md),
[how the card comes and goes](../state/services/host/card-on-the-screen.md)).

`click {at, name, reason, kind}` clicks one button, link or tab for the person, once
in an ask. `name` is the words on it, `reason` one sentence that is shown and kept in
the use record, and `kind` is `asked`, `unsure` or `changes`. The call stays open
while the person decides, 55 seconds at most, and answers what was clicked and who
decided, or why nothing was
([click once, when it is right](../state/services/host/click-when-asked.md)).

`ask_owner {question, choices, recommended, reason}` asks the person who
owns the conversation to make one decision. The question is one line of at
most 20 words; there are two to four choices, each a short label and one line
on what happens if picked; `recommended` is the index of the one the agent
would pick and `reason` says why in one line. Anything longer, a line break,
two labels alike or a recommendation past the choices is refused before
admission with a code that says what to fix (`ask_question_too_long`,
`ask_line_too_long`, `ask_choices`, `ask_recommended`, `ask_not_one_line`),
so a refused ask writes no audit record.

The ask is kept on the conversation's summary (`summaries.ask`; a later ask
replaces it) and nowhere else, written as every summary is, under the
summary lock a delete erases it under. Every list row of that conversation
the owner reads carries it as `ask`, which is how each window and the
floating panel learn of it, followed or not; a device the conversation is
shared with lists the conversation without it. Asking moves the conversation
to the top of the list and out of the archive, so it is never past the
list's bound or out of sight. The owner's next message in the conversation
is the answer, a tapped choice or anything they type. The ask waiting when
the message is sent is the one it answers, and the summary write that
records the message also takes the ask down: the list never shows the
message with the question still up, and one the agent asks after it stays.
A message refused on its way writes no summary and answers nothing, and
neither does a message from someone the conversation is shared with, a
usage-limit continuation or an external event the gateway sends for the
owner: whether a message is the owner's own is read from the same saved
facts `read_turn` reads. Removing an accepted answer from the queue
does not restore the question. A reply from a question card carries
`ifAskId` on send or steer and on receipt lookup. The command binds
the ID with the message bytes. Cedar decides whether this person can answer
the current question. The gateway checks that decision and the exact ID
before attempting delivery. Under the summary lock it checks again before
taking app context or arming permission rules, and links the waiting decision
to the execution and caller about to answer it. The link records an attempt.
The SDK invocation owns admission and the answer text. The command receipt
owns replay. Recovery reads committed history without taking a command lease.
At both checks the gateway compares the question ID before repairing an
earlier attempt. SDK queue membership or a native injection repairs only
the matching decision. The SDK records submission time on the initial
scheduling edge and injection time when it records provider acceptance.
The decision uses the relevant record time and preserves newer summary
content. Audit and storage acknowledgements remain independent. Missing
time or uncertain delivery leaves the attempt pending.

A native steer releases the summary lock once its input is saved, before
waiting on the provider. A new question can then replace the old one while
the provider decides whether it took the steer. The later acknowledgement
leaves that replacement waiting.

| Ordering | Result | Evidence |
| --- | --- | --- |
| Question B replaces A before a queued reply to A arrives | Settle with `stale_permission` and no effect. B stays open even when its labels match A. | `a_queued_answer_cannot_answer_the_replacement_ask` |
| A disappears or changes during preparation | Refuse before taking held app context or arming permissions. The next valid message carries the context. | `a_replacement_during_preparation_refuses_the_answer` |
| B has an unwritable answer when a reply to A arrives or finishes preparation | Refuse A before reading B’s attempt. Keep B’s binding. | `an_unwritten_answer_blocks_another_request_after_reopen`, `a_replacement_during_preparation_refuses_the_answer` |
| Binding precedes the first SDK write | Complete history without that execution allows a fresh answer. A mismatched actor fails closed. | `a_bound_answer_requires_matching_saved_evidence` |
| The cold read reaches its head with an unreadable unit | Keep the binding. A skipped unit could contain the original answer. | `a_cold_history_gap_cannot_clear_a_bound_answer` |
| ACP releases the lock after refusing preparation or enqueue | A typed pre-send failure permits a fresh answer. A timeout after sending keeps the answer guarded. | `steering_distinguishes_failed_preparation_from_a_lost_reply`, `pending_or_ready_file_preparation_cannot_dispatch_at_steering_expiry` |
| A restored result or later settlement contradicts non-delivery or injection | Reject the contradiction even when cleanup wraps the original error. | `steering_evidence_survives_settlement_revisions_and_restore` |
| Native steering fails before the first provider poll or after explicit nonconsumption | The saved refusal leaves the question answerable by a fresh request. | `scheduling_a_close_before_native_steer_is_polled_releases_the_save_check`, `a_bound_answer_requires_matching_saved_evidence` |
| Only input is saved, or delivery is uncertain after handoff | Block a second answer and auto-pick. | `scheduling_close_interrupts_stalled_native_steering_and_retains_caller_cause`, `scheduling_unsupported_and_ambiguous_steering_are_never_replayed`, `an_unconfirmed_steer_blocks_card_replies_and_auto_pick` |
| Queue admission or injection survives missing or failed acknowledgement | Recover the recorded answer time and text once. The original command keeps its failure. | `an_injected_answer_recovers_its_record_time_despite_a_failed_audit`, `an_unwritten_answer_blocks_another_request_after_reopen` |
| The decision write fails after queue admission | Repair from the saved answer, even on exact replay. A fresh request cannot send it twice. | `a_failed_decision_write_recovers_the_admitted_answer` |
| The decision store remains unavailable after admission | Keep the original receipt and refuse duplicate admission even after reopening. | `an_unwritten_answer_blocks_another_request_after_reopen` |
| The provider waits on a new question before acknowledging a steer | The new question lands and stays open through acknowledgement. | `a_native_answer_allows_the_provider_to_ask_before_acknowledging` |
| B is answered, C arrives, then the client retries | Replay the original result. Changing or dropping the bound ID conflicts. | `a_queued_answer_cannot_answer_the_replacement_ask` |
| An ordinary message arrives without an ID | Continue answering the current question when the sender is eligible. A missed decision write is recovered before a card reply. | `a_queued_answer_cannot_answer_the_replacement_ask`, `a_saved_ordinary_answer_is_recovered_before_another_card_reply` |

Cedar's `owner.ask_owner` (`conversation.ask_owner`) admits
any turn of the owner's agents on their own live conversation, one another
agent started included: a coordinator woken by a thread's report is who most
needs to ask. Asking changes nothing else.

```mermaid
sequenceDiagram
    participant Agent
    participant Tools as nessa-agents
    participant Gateway
    participant Meta as metadata summaries.ask
    participant List as followed list
    participant Window as desktop window
    participant Panel as floating panel
    participant Host as system notices
    Agent->>Tools: ask_owner {question, choices, recommended, reason}
    Tools->>Tools: check bounds (refused before admission)
    Tools->>Meta: keep ask on the summary (replaces any earlier one; top of list, unarchived)
    Tools-->>Agent: {asked, askId}: end your turn
    Note over List: the tool result commits a record and wakes every list
    List->>Window: row.ask
    List->>Panel: row.ask
    Window->>Host: notice titled with the question (review notice path)
    Panel->>Panel: tab added at the end with a dot, not shown
    Window->>Window: card with choices in the chat
    Window->>Gateway: send the tapped label with ifAskId
    Gateway->>Meta: check the waiting question and its addressee
    alt question changed or sender cannot answer
        Gateway-->>Window: settle stale_permission without a turn
    else question still matches
        Gateway->>Meta: lock, recheck and link the question to this execution
        opt native steer
            Gateway->>Meta: release the lock after save, before the provider replies
        end
        Gateway->>Meta: after admission, save the message and clear only the answered ID
        List->>Window: row without ask, card and notice go
    end
```

`request_access {access, reason}` asks the owner to raise the conversation's
access to `auto` or `full`, for the agent's one-line `reason`. It is an
`ask_owner` ask that Nessa writes: the question ("Allow full access in this
chat?"), the choices Approve and Not now, and Not now as the recommended one,
so nothing that picks for the person ever raises access (an auto-pick reads
`OwnerAsk::auto_pickable`, which is false for it; no auto-pick ships yet). The ask carries `access`, the
mode, and the list row adds the three plain lines of what approving allows
(`RaisedAccess::grants`, the one place those words live). A stored row whose
question or choices differ from what Nessa writes for its access is refused
as damaged. A chat already at that access or more is not asked
(`access_held`); that check reads the saved mode, so a change landing at the
same moment leaves at most one card too many or too few, and grants nothing.
It is admitted under its own action, `conversation.request_access`
(`owner.request_access`), in a turn the owner started only: the card speaks
in Nessa's words, so an agent nobody asked to work never puts it in front of
the owner.

Approving is the person's: a client draws the ask as the red access card and,
on Approve, first sends the owner's own `sessions.setApprovalMode` (the
same command the composer's access picker sends), and sends Approve as their
message only once the conversation's view says it runs at that access: the
end state, not the command's reply, so a change held for a turn's end or
still on its way sends nothing yet, and an ask that leaves first sends
nothing at all. The card stays to list what was allowed. Approve waits while
a turn is at work, since the Approve it sends goes as the person's next
message. (The composer's own picker changes a running turn's access at once.) The person can
still type "Approve", so the word is their answer and never the agent's
access: the agent reads that from its next commands.

Both windows draw the card from one record per chat that one table moves
(`src/conversation/model/access-approval.ts`, `stepApproval`, a test per
row). The window keeps the record, not the card
(`src/conversation/ui/access-approvals.ts`), so a card that leaves the
screen while the access waits for a turn's end finds it again. Each window states the chat's facts as their owners say them, and each
look at them is judged whole, the ask first: the ask on the list row, the
access the conversation runs at, where a change on its way is headed, a turn
at work, and the view's revision. "At" an access means that access or more
(Full is more than Auto, Auto than Ask), as the gateway's `held_at` counts
it: Approve never lowers the chat's access, and a chat already there sends
no command.

| State | Event | Next |
| --- | --- | --- |
| (none) | Approve, chat already at the access | raising, then raised taken, no command |
| raising | the access command is taken, or held for the turn's end | waiting, at this view, then that same look judged as waiting is |
| raising | another change is on its way, or it is refused | ended, saying which |
| raising, waiting, due, ended | the row's ask is not this one (in any look, the raise's own too) | gone, nothing sent |
| waiting | a change on its way to at least this access, or a turn at work | waiting |
| waiting | a change on its way to less | ended: didn't change |
| waiting | runs at this access | due |
| waiting | access not known, no change named | waiting |
| waiting | runs at less, in the view of the raise | waiting |
| waiting | runs at less, in a newer view | ended: didn't change |
| due | a card starts the answer | answering |
| answering | anything (the ask leaving is this answer landing) | answering |
| answering | the answer went / did not | approved / ended: not sent |
| approved | no ask, or this one, at this access | approved |
| approved | another ask, or runs at less | gone |
| ended | Approve again | raising |

```mermaid
sequenceDiagram
    participant Agent
    participant Tools as nessa-agents
    participant Meta as summaries.ask
    participant Window as desktop window or panel
    participant Gateway as sessions.setApprovalMode
    Agent->>Tools: request_access {access: full, reason}
    Tools->>Meta: Nessa's ask {question, Approve | Not now, recommended: Not now, access: full}
    Tools-->>Agent: {asked, askId}: end your turn
    Meta-->>Window: row.ask with access {mode, grants}
    Window->>Window: red card: question, reason, Approve, Not now
    Window->>Gateway: owner's own access change to full
    Gateway-->>Window: taken
    Gateway-->>Window: conversation view: access full, nothing changing
    Window->>Meta: owner's message "Approve" takes the ask down
    Window->>Window: card lists the three grants
```

### Setting levels

Every Nessa setting has one level, and the access policy decides from the
level alone what an agent may do with it (`setting.change`,
`domain::Setting::level`): the owner on their own surface changes any level
(`owner.setting_change`), and a turn the owner started changes only one at
`agent_changes` (`agent.setting_change`), such as a reply style or a model.
`agent_fills` settings (MCP servers, channel defaults) are saved by the
owner's Save, `owner_types` ones (keys, tokens, sign-ins) are only ever typed
by the owner, and `raises_access` ones (access, sharing, linking, permission
rules, trusted apps) are never an agent's: of these only a chat's access can
be asked for today, on the red card above. A setting listed in
`domain::Setting` cannot compile without a level; a new setting method is
listed there by whoever adds it, as nothing ties the two.
`application::setting_change` is how a caller asks. No production caller uses it yet: settings shown in the chat
(the next step) are the first, and until then each setting keeps the guard it
had. The level is a fact Nessa states about the setting, as a resource's
owner is: the policy holds the rule for each level, and the one match in
`Setting::level` keeps a listed setting from shipping without one.

The gateway submits continuations and external events with the person as
sender, so `read_turn` tells them apart from typed turns by facts each kept by
one owner and never changed after admission:

| Origin | Saved fact | Owner |
| --- | --- | --- |
| `continued` | the turn's execution id is a scheduled row's, which names the turn it continues | scheduled-message store (`continued_from`) |
| `event` | the turn's surface is `event:<source>` and no credential has that id | event admission (`EVENT_SURFACE_PREFIX`) |
| `person` / `grant` `device` | the turn's surface is the credential it was sent with; how that credential was issued says what it was issued to: `phone` (owner phone pairing), `computer` (a bearer token on the gateway's computer: the desktop app or command line), `pairedDevice`, `peer`, or `unknown` | credential registry (`CredentialDeviceSource`) |

A credential's proof never changes once issued, so a revoked phone still reads
as the phone its old turns came from. There is no device name: pairing keeps
none. It keeps no copy: the
SDK records are written once at admission and never changed, so the words the
chain ends at are the owner's own. With `earlier` (at most 3) a chain that
reaches the person also brings their messages before it in that thread, and
the thread's first, so the agent can tell what they meant. It decides nothing either. The reading agent
judges whether those words cover what it is asked to do.

```mermaid
sequenceDiagram
    participant P as Person
    participant A as Parent agent
    participant G as Gateway
    participant B as Child agent
    P->>G: "close it when done" (saved: person, turn 7)
    G->>A: turn 7
    A->>G: send_message(child, "please close")
    G->>B: Agent-authored input {A, turn 7}: "please close"
    B->>G: read_turn(A, turn 7)
    G-->>B: [{origin: person, device: phone, said: "close it when done"}], startedBy: person
    A->>G: close_thread {sessionId: child}
    G-->>A: closing (A created it)
```

An optional `requestId` makes an intentional command retry recoverable. Creation,
submission and stop use the existing durable command coordinators. Default
conversation/execution IDs derive from source identity, request and purpose, so
retrying creation or submission retains their target. A retry preserves thread,
text and mode. Queued and steering submissions share the existing command
namespace, so switching between them under one request conflicts. Passive notes
retain their existing separate note namespace: switching between passive and an
active mode is a different existing operation, with no cross-namespace conflict
or deduplication guarantee. Repeating a passive request with identical text returns
the original note; changed text conflicts in the note owner. A caller retrying a stop should preserve
the returned `turnId`; without it a changed active turn produces a conflict
rather than proving that the earlier stop completed. An omitted `requestId`
means a new command on each call.

## Reports back

A queued or steering `send_message` reports back when its turn ends
(`reportsBack: true`). The report is a new queued agent-authored turn in the sending
conversation, attributed to the child and watched execution, that names the
thread and execution, the outcome, and the thread's final visible reply: the
text after its last tool step, thinking left out, cut so the whole report fits
the conversation's input limit. It queues behind whatever the sender is doing,
so a sender that ended its turn is woken, and one still running reads it next.
A passive note starts no turn and reports nothing.

`service/sending/thread_reports.rs` owns this, and `ThreadReportStore` keeps every
waiting report durably: `LocalThreadReports`, one row per report in
`conversations/thread-reports.sqlite3` (version 1; a version this build cannot
read refuses the gateway, ADR 202). There is no count limit and no lifetime: a
report waits until its turn finishes, its thread or parent is deleted, or its
person may no longer view the thread.

The send saves and registers its report before it submits, so a turn that ends
at once is not missed, and again after a submit that succeeded, so a
concurrent retry that failed cannot let it go. A saved report identity is bound
to its child, watched execution, parent and caller. `LocalThreadReports::save` refuses a conflicting binding rather than
installing another watch, and cleanup deletes only a row for the named child.
The storage conflict and child-scoped cleanup regressions enforce these rules.
A report that cannot be saved is
not promised (`reportsBack: false`). The send then looks once, so a retry of a
turn that already ended still reports. A refused send asks the thread's saved
history: with no turn under its execution, the report goes; with one, it waits
for that turn like any other.

A look happens after each invocation of a watched thread (`ThreadReportHook`),
after a watched queued turn is withdrawn, after a watched thread closes, and at
start for every thread a saved report waits on. One look runs per thread at a
time; one asked for meanwhile runs after it. Each look checks that every person
with a report waiting may still view the thread: a refusal, or a thread gone,
lets that person's reports go and tells them nothing. It reads the thread's
saved invocations, from its agent when it is open and from its committed
history when it is not. A watched execution is finished once its settlement is
saved: settled, or cancelled, or injected into the turn its scheduling names as
`target` once that turn has settled, whose outcome and reply are then its own.
The hook runs before the settlement it follows is saved, and a failed turn
makes the agent cancel the turns queued behind it after that. The gateway's
existing queued-receipt watcher also asks for a look after its SDK receipt
settles, including receipts already settled when first watched. That final
wake does not depend on how long hooks or final storage take. Early looks
keep looking for up to five seconds while a watched turn is settling.

The report's execution identity derives from the send's source, request and
purpose. The parent's own history is what says it has the report: each
delivery first reads it, and one already there is settled, not queued again; a
second submit under the same identity answers from the first. Delivery queues
the report into the parent directly, not through the command store, so it never
meets the person's own commands. Each delivery runs on its own; one the parent
cannot take yet (too many conversations open, storage not answering) tries again
with growing waits, up to a minute, until the gateway retires, and then stays
saved for the next start. A report leaves the store only once its parent has
it, or refuses it for good (deleted, gone, or an invalid message).

At start the saved reports are loaded and their threads looked at, sixteen at a
time. A report this run saved before the load read it is left to its own send,
not taken for an earlier run's.

| When | What happens |
| --- | --- |
| Exact report binding saved again | Existing row retained; no replacement |
| Report identity reused for another child, execution, parent or caller | Store refuses registration; original row and watch remain |
| Failed-send cleanup names another child | Original child's saved row retained |
| SDK receipt settles after the hook's early look ends | Receipt watcher wakes a new look after final settlement |
| The send's submit succeeds | Report saved and held; one look |
| The send is refused, no turn saved | Report let go |
| The send is refused, a turn saved | Report waits for that turn |
| The report cannot be saved | `reportsBack: false`; the send goes on |
| Turn settles or is cancelled | Report queued into the parent, then let go |
| Steer injected into a turn | Reported with that turn once it settles |
| Queued turn withdrawn, or thread closed | Look; reported `cancelled` |
| Parent cannot take it yet | Retried until it is taken |
| Parent already has it (crash before settle) | Settled, not queued again |
| Gateway retires before delivery | Stays saved; the next start delivers it |
| Saved by an earlier run, turn finished | Delivered at start |
| Saved by an earlier run, turn unfinished | Reported at start: `interrupted` when no result was saved, else that saved result and reply |
| Parent's agent cannot open in this run (configuration, placement) | Not retried in this run; stays saved for the next start |
| Person may no longer view the thread, or it is deleted | Let go, nothing told |

No turn the earlier run left unfinished runs again after a restart, so a saved
report whose turn saved no result is reported `interrupted`;
`restored_unfinished` owns that decision, and is what changes once interrupted
turns resume. A thread cannot report to itself. Two agents that keep messaging
each other keep reporting to each other: that is their own conversation, and the
person stops it as they would any turn. Tests:
`a_thread_turn_reports_its_outcome_and_reply_back_to_the_sender`,
`saved_thread_reports_are_delivered_after_a_restart`,
`a_start_reading_a_report_this_run_saved_leaves_it_to_its_send`,
`a_long_reply_is_cut_so_the_whole_report_fits_the_input_limit`,
`waiting_reports_survive_reopening_until_settled`.

For example, call `send_message({sessionId, message: "Review the change"})`,
then either end the turn and let the report wake it, or wait in place with one
`subscribe({sessionId, turnId})` naming the returned execution. That call
waits up to 30 s (its default) and answers `turn: {finished: true, outcome,
reply}` as soon as the turn ends, at once if it already had; `finished: false`
means it still runs. The reply is read as the report reads it
(`thread_turn_end`), so both always agree. While such a call waits, the turn's
report holds back (`await_thread_turn`). Once the relay has written an answer
holding the whole reply, the report is let go (`claim_thread_report`, run from
the answer's `delivered` hook). A call that gives up, or whose answer is never
written because it was cancelled or its caller went, looks again so the report
is sent as usual. Test:
`one_subscribe_naming_the_sent_turn_returns_its_reply_in_place_of_the_report`.

To read a thread's events instead, call `subscribe({sessionId, replay: true})`
and continue with the returned `cursor` as `after` until `more` is false; use
`waitMs` when waiting for later changes. A page holding only events the
projection leaves out (message text, thinking) is read past, never answered
empty with `more: true`, which once had an agent walk a streamed reply one
invisible page at a time. An answer ends at the first `turn.ended`, which comes
with `turn: {outcome, reply}`. That is the turn's settled end, the one its
report carries, so it can be ahead of the event's own local outcome when
settlement replaced it; the settlement events follow after the cursor.

## Source authority

### Authorship carried into the target

The source turn admitted by `admit_agent_tool` is the only authority for a
`send_message` author. The target's normal access check still decides whether
the verified principal may write there. A successful agent send records the
source conversation and execution in both the message sender and turn
initiation. A report records the child conversation and watched execution as
its author. Those identities describe origin; they do not confer owner
initiation or a share grant. The target's tool policy sees an agent turn, not a
person turn. A passive send records that origin on its note without starting a
turn. The model receives the same author label as structured context ahead of
the message text.

| Event and prior state | Saved author and effect | Retry or later authority |
| --- | --- | --- |
| Verified source sends queued or steering text to an accessible target | Agent(source conversation, source execution); submit once | The exact same request retains that origin; changed origin or text conflicts |
| Agent steering arrives while a person-initiated target turn runs | The agent input waits for its own turn, even when native steering is available | It cannot inject calls into a turn with the person's authority |
| Verified source leaves a passive note | Agent(source conversation, source execution); record only | Same request and text returns the same note; no turn or report begins |
| Verified source attaches turns of its own chat to a queued or steering message | Nessa copies what the person wrote in them, saves it on the message beside the agent's text and gives it to the model as a block of its own ([rules](../../design/features/agents/person-words.md)) | Quoting the person gives the message no authority of theirs: its author stays the agent. A turn the person did not write is refused and nothing is sent |
| An accepted agent note is waiting when a person starts the next turn | The note retains its agent author and can be carried into the turn | No grant read or owner attribution is needed for this admitted note |
| A person forks an agent-authored chat or switches its provider | Copied input retains its typed agent source through save/restore, model history and transcript | The source remains origin only; the new turn uses its own admitted authority |
| Watched child turn settles and its report is delivered | Agent(child conversation, watched execution); queue once in parent | A restored delivery reads the parent's saved execution before retrying |
| Target access is refused before submission | No target turn or note | An earlier saved target receipt remains the authority for an exact retry |
| Public input admission, incremental save or full restore receives disagreeing sender and initiation origins | Reject before accepting or appending the input | Prior committed history remains unchanged; encoding must not repair the sender |
| An agent-authored target turn calls an owner-only agent tool | Cedar sees agent initiation and refuses | The prior owner's authorization is not inherited by the target turn |
| An agent-authored target turn calls `read_turn` | Cedar's `owner.read_turns` admits it on the owner's live conversations: it only reads | Reading the chain grants nothing; every other agent tool is still refused |
| An agent-authored target turn calls `ask_owner` | Cedar's `owner.ask_owner` admits it on the owner's live conversations: it only asks | The owner's next message is the answer; asking grants nothing else |
| A turn calls `request_access` | Cedar's `owner.request_access` admits it only in a turn the owner started; Nessa writes the ask | Only the owner's own `setApprovalMode` raises access; the agent's word never does |
| An agent-authored target turn lists command hosts or calls `run` | The command policy receives an Agent principal; Cedar refuses host and run questions with `command.agent_host` | No command lease starts; an unpermitted host is not offered, and the policy refusal is logged |


The relay supplies source session identity; tool arguments supply no owner,
source identity, credential or approval override. The conversation application
captures the source's live lease and running invocation, including its original
actor and initiation. The `conversation.agent_tools` Cedar action decides
whether it may represent the source owner. `owner.agent_tools` admits owner
initiations on their own live conversation and denies grant-origin turns. A Drive
grant allowing a tool does not acquire owner-wide authority over other threads.
Existing target Cedar admission still decides access to each target.

Source execution, lease, actor, and initiation are captured once from the live
snapshot. After any wait for the live map or snapshot, the service reloads source
metadata immediately before synchronous Cedar evaluation. That metadata read
supplies current owner/organization/deletion facts; the earlier existence read
is diagnostic only. A deletion fence committed during those waits is therefore
presented to Cedar rather than replaced by the earlier un-deleted record. The
snapshot's execution and actor are not selected again after the metadata read:
a later turn must not inherit this call's attribution. No conversation-wide or
deletion-cleanup lock is retained for source admission. The policy decision is
its admission point; admitted audit supervision and post-audit cancellation keep
their existing semantics.


The source decision is acknowledged in `audit/agent-tools` before target work.
It records source conversation/execution/lease, original principal/surface,
delivery call ID, raw logical request ID, source/tool scoped command ID, tool,
target and deciding policy IDs. The scoped command ID remains the action identity
passed to the existing command or note owner; the logical ID is attribution, not
a replacement idempotency namespace. Target
commands retain their ordinary receipts, audit and permission behavior. Audit
failure is visible and prevents successful admission. Its writer uses the same
immutable private-file publication and directory sync as other conversation
control audit adapters. Audit delivery does not depend on an MCP response writer.

The token identifies a provider open, which can span several turns. The running
source execution is resolved when the call is admitted; the token alone does not
prove a request was emitted by a particular earlier execution. It is an opaque
source grant, not an owner's product-session credential. Already admitted work
can finish after source cancellation, as ordinary command admission does.

## Observation and cancellation

`subscribe` holds one independent committed SDK reader, not an Agent handle. It
projects execution/tool IDs, kinds, statuses and outcomes; it omits message
content, thinking and tool arguments, except an ended turn's final reply (the
text after its last tool step), cut to fit the answer. A history gap or invalid/reset/pruned
cursor is an explicit refusal. A callback does not run inside a transition,
and receiving events does not cause a model turn or enqueue another message.

The tool returns up to 16 semantic facts per read step, with a maximum 256 MiB
logical input budget because a stored semantic fact may span physical records.
Only the metadata projection is returned, and tool result JSON is bounded to
32 KiB before the MCP text/structured duplication. At most four observation calls
run at once for one source conversation, leaving capacity under the relay's
eight concurrent calls per connection. Independently, one source conversation
holds at most eight physical source-admission owners across all tools. Both
bounds are per source, never a gateway total, so they grow with the agents; a
source's entry leaves with its last permit (`SourcePermits`). The permit is
acquired without waiting before spawning and is retained inside the detached
owner until metadata/admission/audit work physically ends. Cancelling an observer
releases its observation slot but does not free that physical permit. Further
admission from that source refuses unavailable while all eight are retained. Shutdown still waits
for retained service admission, or reports its existing bounded drain failure.
Initial source certification has a ten-second preparation bound beginning before
source admission; setup, reauthorization and reads share cancellation and their
current phase deadline. Idle reads poll at up to 250 ms for at most `waitMs` (maximum
30 seconds), and each read rechecks current target access. All successful replies,
including an empty cached cursor at the wait deadline, pass one final current
target access check after observation. That delivery check shares source
cancellation and has its own ten-second bound: an expired observation deadline
cannot certify access. Refusal, cancellation, or an unavailable delivery check
returns an error without events or cursor; a successful delivery check can add up
to ten seconds beyond the observation wait. SDK cursor progression
makes coalesced notices harmless; the tool keeps no subscription registry.

Call cancellation, disconnect and source token revocation signal the pending
observation to stop and drop its reader. This does not stop the observed thread.
A create/send/stop already admitted by the command coordinator retains its
supervised receipt/audit lifecycle even when its answer is lost. Cancellation
is not a claim that an external effect was rolled back.

## Channel placement during owned preparation

Owned creation asks the existing channel start owner for placement and the
initial preset while holding thread admission and after verifying the exact
running source. Stable channel placement travels in the existing preparation
description; the coordinator's existing spawn binding retains the admitted
preset. The factory validates that binding and forwards its original preset to
ordinary child creation. A later parent preset change does not change an exact
retry's task identity or child policy. A caller cannot supply either choice;
permission answers are not copied. A source outside a channel, or an explicitly
remote environment, retains the ordinary channel start owner's no-channel choice.

| Ordering | Required result | Regression |
| --- | --- | --- |
| Same-channel source starts an owned child | The child and its SDK spawn-policy binding retain the source channel's current preset, including a person's Ask override of the channel's Auto default | `owned_threads_use_channel_start_without_accepting_caller_overrides` |
| Agent supplies a preset or channel override | Refuse invalid input before child preparation, provider open or child metadata | same regression |
| Parent preset changes after owned creation, then the exact command retries | Return the original Ready receipt, child preset and SDK policy, with no second provider open | same regression |
| A prepared child is restored | The preparation description supplies stable channel placement and the existing spawn binding supplies its original preset; omitted channel denotes ordinary default placement | existing owned recovery tests and the channel regression |

## Service admission order

Report capture and delivery preserve the typed author independently of the
original receipt actor. Their shared source predicate and canonical-command
exclusion distinguish these cases:

| Existing delivery | Required interpretation | Regression |
| --- | --- | --- |
| Exact child and watched execution, matching actor and payload | Typed agent report; retain its admission guard through supervised queue acknowledgement | `report_authorship_matches_exact_agent_origin_and_preserves_legacy_person_records`, registry admission tests |
| Another typed child or execution under matching report text | Not this report's delivery or acknowledgement | author matrix above |
| Legacy Person-shaped report with no canonical person command | Preserve old report history and its canonical successors | explicit legacy fixtures in the restored-report tests |
| A canonical person command anywhere in the delivery chain | Person work; neither Stop capture nor delivery acknowledgement may adopt it as a report | legacy collision and author-matrix tests |
| Legacy receipt evidence cannot be read | Retain the obligation and retry; unknown history cannot acknowledge or replace it | registry unavailable-evidence tests |
| A person replays a new Agent report's exact actor, identity and text | Refuse re-authorship; the typed report remains eligible for its real Stop | `a_person_cannot_reauthor_a_typed_report_by_replaying_its_actor_and_text` |

Thread admission is one lock per family: a chat and every thread its agents own,
at any depth, named by the chat at the top (`OwnershipCoordinator::root_session`).
A child keeps its ancestry after it closes, so a chat's family never changes. The
lock guards what one family must not do twice or out of order:

- a Stop selects a parent's running turns and its threads' turns while no thread
  is being made and no message is being queued in the family, so a stopped parent
  gains no thread or work the Stop missed;
- an agent's `create_thread` or `send_message` checks that its own turn still
  runs and was not stopped, and acts, in one step;
- two creations at once cannot both take the last place under
  `subagents.maxLiveThreads`;
- a thread report, a resumed turn, a scheduled message and a named-file nudge
  each read the history and queue at most once.

It is held while a chat opens, which can wait minutes for that chat's machine, so
it must not cover chats outside the family. Within a family a send or Stop still
waits for that opening. An agent's message to a chat of another family takes both
locks, in the order of the families' ids.

Commands that serialize owned-thread work acquire their family's thread admission
before shared service admission. An export takes exclusive service
admission. Recovery and recursive Stop use the same order as submission,
preparation, report delivery and scheduled delivery; an admitted reader must not
wait for a thread owner whose reader is queued behind an export writer.

| Ordering | Required result | Regression |
| --- | --- | --- |
| A chat's machine is being woken while another chat sends and stops | The other chat's send is queued and its turn cancelled without waiting for the machine | `a_chat_waiting_for_its_machine_holds_up_no_other_chats_send_or_stop` |
| Any two of a chat, its thread and that thread's thread act at once, also after a thread closed | They take turns; a chat outside the family does not wait | `every_thread_of_a_family_shares_one_admission_and_no_other_chat_does` |
| Recovery reader, export writer and scheduled delivery compete | Recovery queues for thread admission before requesting its reader; all three owners settle within the existing five-second test bound | `recovery_export_and_scheduled_delivery_share_one_admission_order` |
| An ordinary command waits for thread admission before supervised Stop, then export queues | Stop waits for thread admission before requesting its reader; export acquires within the unchanged five-second cycle bound, before disk-backed command completion. Both commands then settle under the fixture's existing `TURN_HOLD_HANG` ceiling, sharing one completion deadline; Stop retains its exact receipt and single cancellation | `owned_stop_export_and_submission_share_one_admission_order` |
| The outer Stop caller disconnects while its supervisor waits for thread admission | The original supervisor reaches provider cancellation before any replacement command; the existing export admission drain then joins its physical command completion before retry reads the actor and receipt without cancelling twice | `owned_stop_export_and_submission_share_one_admission_order`, lost-caller case |

The guards retain their existing lifetimes. Recovery keeps its weak live handle
while waiting and rechecks the slot after admission. Stop releases thread
admission after capturing its durable selection and retains service admission
through the selected effects. Cancelling an observer does not release a
supervised operation's owners.

## Ordering and regression evidence

| Order or failure | Behavior and test home |
| --- | --- |
| Source running owner asks for target | Original actor and source/target attribution preserved; `tests/conversation/agent_tools.rs`. |
| Source tombstone commits while initial metadata reply/live snapshot acquisition is delayed | Fresh metadata reaches Cedar after source snapshot capture; deny before target dispatch and audit the original source execution/lease/actor/call/logical/scoped-command/target; `tests/conversation/agent_tools.rs`. |
| Same delayed source stays unchanged, cancels, or latest metadata read fails | Unchanged source remains admitted; cancellation retains its existing allowed decision audit but starts no target; metadata failure returns its typed error without inventing an authority decision; same tests. |
| Missing running source or call already cancelled | No source admission/audit or target effects; same tests. |
| Grant origin or foreign/deleted source | Cedar denies; complete source truth table in `tests/conversation/access_policy.rs`. |
| Admission audit fails | Typed failure before target dispatch; `tests/conversation/agent_tools.rs`. |
| Explicit logical request through Relay | Raw request and scoped command identities both reach audit; create/send/stop remain separate and another source derives a different command; `tests/conversation/agent_tools.rs`. |
| Repeated request | Existing command receipt owns active retry/conflict rules; stable defaults tested in `composition/conversation_tools.rs`. |
| Passive send and retry | RecordOnly note is saved once, changed text conflicts, and provider execution count stays unchanged; actual Relay test in `tests/conversation/agent_tools.rs`. |
| Steering and queued mode change | SDK retains Steering intent and its non-native queue fallback; queued/steering changed mode conflicts in the command fingerprint; same Relay test. |
| Default stop on a running worker | Real provider cancellation names the running execution once; explicit retry returns the original stop receipt; same Relay test. |
| Omitted optional tool argument versus explicit null, non-object arguments, object-shaped or unlisted enum values | Omission alone selects a default; every other shape outside the published schema is refused at decode. One shared presence-aware Serde decoder rejects null for every published non-null optional scalar before source admission. The schema-driven argument matrix covers all four tools; the actual Relay null-stop case leaves the active execution, cancellation count and source audit unchanged. |
| Tools before late attachment | Explicit unavailable; same adapter tests. |
| Multiple built-ins/configured collision | Each server's own name/digest used; `tests/composition/mcp_servers.rs`. |
| Cancellation/disconnect/revoked grant | Existing relay stops affected calls; `tests/mcp_servers/built_in.rs`. |
| Incomplete save, duplicate reads, cursor recovery | SDK committed-event reader owns visibility and replay; SDK record storage events tests. |
| Slow or oversized observation | Reader permits, step/response budgets and timeout refuse explicitly. |
| Delayed stop versus newer execution | Existing exact-execution stop coordinator owns cancellation; `tests/conversation/mutation_commands.rs`. |
| Running parent followed by enough Injected steering children to leave the message window; idle with queued work | Authoritative application snapshot resolves the parent or no active turn; shared service regression and the Relay active-stop regression in `tests/conversation/agent_tools.rs`. |
| Repeated observer cancellation during blocked source metadata | Four observation slots return, but eight detached source owners retain separate permits and service admission; that source's ninth fails before metadata I/O, and shutdown drains only after release; same tests. |
| Target deleted or policy revoked while Page/Idle read is blocked | The final delivery check refuses before any event or cursor is returned; `tests/composition/conversation_tools_subscription.rs`. |
| Prior Idle checkpoint, then target revoked during another read, reauthorization, or idle sleep as deadline expires | The cached checkpoint still passes final delivery admission; refusal returns no prior cursor; same tests. |
| Final delivery authorization is blocked while source cancels or its delivery budget expires | Cancellation returns cancelled; ten-second delivery timeout returns unavailable, without events/cursor; same tests. |
| Read returns a typed storage/capacity refusal after target access changes | Preserve that refusal; no delivery certification or successful output is introduced; same tests. |
| Access still holds after delayed Page/Idle or observation deadline | Deliver the projected metadata or empty checkpoint after fresh authorization; same tests. |
| After checkpoint followed by another incarnation, backwards Page/Idle, duplicate Page, or Page at the retained outer boundary | Shared application EventProgress rejects event_cursor_invalid before projection or cached-cursor replacement; actual follow regressions in `tests/composition/conversation_tools_subscription.rs`. |
| Now/Beginning first Idle then Preparing and another Page/Idle | First Idle establishes continuity; Preparing retains it. Wrong incarnation and backwards progress refuse, while trailing events and nondecreasing Idle remain valid; same tests. |
| Now returns its first Page without a prior checkpoint | Accept the source's captured starting position; no prior cursor is fabricated; same tests. |
| Subscribe supplies after together with replay:true or replay:false | Reject invalid_request by field presence before source admission or reader opening; actual Relay regression in `tests/conversation/agent_tools.rs`. |
| A subscribe naming a turn starts before the turn ends | The turn's report is held while the call waits; a whole reply in an answer that fits claims it, and a call that times out or reads only events lets it go; `one_subscribe_naming_the_sent_turn_returns_its_reply_in_place_of_the_report` in `tests/conversation/agent_tools.rs`, holding in `tests/conversation/thread_report_registry.rs`. |
| The report was taken for queuing, not yet submitted, when the call claims it | The claim marks it and delivery checks before each submit, so it is called off; `an_awaited_report_is_held_and_a_claim_calls_off_one_being_queued` in `tests/conversation/thread_report_registry.rs`. |
| The report was already submitted before the call names the turn | The call still answers; the report stays queued, so the reply can come twice, never not at all; same agent_tools test. |
| Cancellation, disconnect or revoked grant after the answer is built, before it is written | The relay drops the `delivered` hook unrun: no claim, the hold drops, the report is sent; `tests/mcp_servers/built_in.rs`. |
| Claim settles the saved report and the store write fails, then the gateway restarts | The row stays saved and the next run delivers it, a repeat of the reply; `saved_thread_reports_are_delivered_after_a_restart` in `tests/conversation/agent_tools.rs`. |
| The awaited turn's history is unreadable, or its end still settling | Looked for again every second; a deadline after an unreadable look answers unavailable, never `finished: false`; unit tests in `composition/conversation_tools.rs`. |

The observation loop previously treated permission to start a read as permission
to publish its eventual result. Separate return paths for page, idle, and deadline
then allowed a cached checkpoint to bypass later authority. Delivery is now one
boundary around the observation result, with the application service remaining
the single owner of target access. The source actor is the already admitted
caller: its supervised source decision/audit is not repeated during observation.
Source cancellation and provider-token revocation still flow through the relay's
watch channel; this final gate does not create a new delegation or source lease.

A page constructor validates one page, and cursor/session validation checks one
identity. Neither certifies a custom adapter's output against the requested start
or a previously observed Idle. The shared application `EventProgress` owner,
extracted from the API consumer, supplies that cross-read decision to both socket
and tool adapters. The tool consumes it before projecting a Page or replacing its
retained Idle checkpoint; no second comparison implementation is introduced.

Ordinary Serde `Option<T>` parsing erased the distinction between omission and
explicit null even though the published tool schemas allow only scalar values.
The adapter now uses one `supplied` decoder for all optional scalar fields:
Serde's default applies only when a field is absent, and a present field must
deserialize as its declared `T`. This preserves the existing typed decoder and
defaults without a second argument validator or field-specific null checks.
The argument regression derives its cases from the published tool schemas.

Serde's derived decoders also accept shapes the published schemas do not: a
struct decodes from a positional array and a unit enum variant from its map
form. So `parse` refuses any arguments that are not an object, and each published
string enum (`mode`, `agent`) decodes only from one of its listed strings. Every
schema constraint is therefore checked when the input is decoded, before source
admission or audit; nothing is validated after admission.

Implementation ownership: `composition/conversation_tools.rs` owns MCP parsing,
serialization and bounded polling; `conversation/application/service/tools/agent_tools.rs`
owns source admission; the existing Cedar access adapter owns delegation policy;
`nessa-conversation-stores/src/infrastructure/agent_tool_audit.rs` owns durable delivery. Event
projection and target admission are shared through the conversation application;
private record formats stay in SDK infrastructure.

## Claims while a report waits after Stop

A taken report has one delivery guard. Its live-admission count can be released
when its submitted turn is waiting or was cancelled; its entry in the existing
queuing map stays owned by that guard until the delivery future ends. This keeps
an in-turn reply claim visible without counting a paused durable report as live
work. The durable report store remains the restart authority. No claim is made
until the relay writes the whole reply, as described above.

| Ordering | Result and regression |
| --- | --- |
| Sender awaits before the report is taken | The watch holds delivery; `an_awaited_report_is_held_and_a_claim_calls_off_one_being_queued`. |
| Live admission is released, then the sender claims its written reply | The same guard observes the claim; releasing twice does not decrement another count, and final drop removes its map entry; the same registry regression checks all three facts. |
| Sender disconnects or its reply is not written | No claim; existing delivery/restart handling retains the saved report; `one_subscribe_naming_the_sent_turn_returns_its_reply_in_place_of_the_report`. |
| An injected turn's host is suspended and resumes | Subscribe and the report both follow the SDK's exact successor, remaining unfinished until it settles; `an_injected_report_waits_for_its_suspended_hosts_exact_successor`. |
| A person stops the parent while a child report becomes ready | Existing durable Stop receipts hold dispatch and cancelled report attempts remain saved for later person input; a report does not restart the stopped parent. |
| Later person input releases an older report, then another Stop withdraws that queued report | Cancelled history without provider work is withdrawal, not a restarted turn. The stress check records the current parent's native session before Stop and rejects any further prompt to it, including a prompt cancelled before producing output; `stress-parent-stop.test.mjs` covers withdrawal, dispatch, and missing recording evidence. |
| Recorded evidence contains a non-frame envelope or a prompt without a usable native session identity | The stress check refuses the absence proof. Its purpose-specific reader admits request/notification and response envelopes, then requires a prompt's session identity before comparing it; full ACP decoding remains gateway-owned. `stress-parent-stop.test.mjs` covers recorder-produced malformed values and valid counterparts. |
| A whole-reply callback from the source turn runs after that turn was stopped | The callback carries its admitted `AgentToolSource`; existing durable Stop receipts refuse that exact execution's claim, retaining the saved report. `a_stopped_source_reply_claim_retains_the_durable_child_report` exercises the application callback after a real Stop. |
| Source A canonically resumes as B, a person stops B, then the detached A callback runs | The SDK's validated source continuation relates A to B. The claim retains the durable row, including after SQLite reopen; `a_stopped_canonical_successor_retains_the_original_sources_delayed_reply` uses actual same-process SDK suspension/resumption and Stop, then checks later-source eligibility. |
| Native Stop is confirmed, then the process dies before turn settlement | The gateway Stop owner reconciles the exact settled Cancelled/Withdrawn receipt with the SDK owed turn using the original actor. It records decline without native cancellation or a successor; Accepted/Attempted remains uncertain. `a_confirmed_stop_survives_process_loss_before_turn_settlement` and `an_unconfirmed_stop_remains_uncertain_after_process_loss` kill real fixture processes at those boundaries. |
| A settled child receipt precedes its validated aggregate root when recovery enumerates the ledger | After restoring the selections, remove only standalone aliases whose exact binding belongs to a validated aggregate's children. Their mapping keeps the root request's actor; other captures retain first-admission order, and a request prefix alone grants no aggregate authority. The real-process confirmed Stop regression checks child-first SQLite order, child actor lookup, and the child's durable NotResumed actor. `a_prefixed_standalone_stop_keeps_its_own_actor` preserves a person's canonical standalone Stop with a derived-looking request ID, including its precedence over a later cascade of the same turn. |
| Saving the earlier Interrupted edge fails before a decline decision is applied | The SDK returns the storage failure and leaves the turn owed; it emits no Declined audit. `a_failed_interrupted_save_does_not_invent_a_decline_decision` checks the successful retry separately. |
| The final NotResumed decision is applied locally, but its save fails | The session owner retains that decision and reports its save outcome separately. The SDK attempts the real decision's audit and preserves independent storage/audit failures. Recovery flushes retained evidence before an empty live owed view can complete or clear the durable mark. `a_decline_audits_its_applied_decision_despite_a_failed_terminal_save` checks both audit outcomes. |
| A final decline commits but its acknowledgement is lost, or settlement observes the retained terminal decision | The same SDK save binding owns retry. Both recovery and settlement retain the unfinished mark until the session owner acknowledges its write; the original actor and final history survive reopening, with no provider cancellation or successor. `confirmed_stop_keeps_its_mark_until_retained_history_is_acknowledged` crosses rejection/lost acknowledgement with recovery/settlement. |
| Report replay finds the source input saved before restart, before its observer has settled the durable row | Input presence proves delivery, while the report store owns settlement. The restart regression waits for actual pending-row removal and then rechecks exactly one input. |
| A later person turn starts before the old callback runs | The old execution remains stopped; its callback still retains the report. A newly admitted source execution can claim the reply; the same regression checks both identities. |
| Stop receipt observation fails before a whole-reply claim | The report remains saved; an unreadable receipt does not prove that its source was not stopped. |
| Source history is unavailable or does not cover an observed Stop identity | Retain the report: a stale or missing source history cannot prove an unstopped canonical continuation. |

The callback checks the admitted source and the canonical continuations validated
by the existing SDK, rather than the conversation's current pause: later person
input can release a pause without reviving an earlier execution. It observes
Stop receipts first, then reads source history that covers those selected
identities; missing evidence retains the row. The receipt observation orders the claim against Stop; a claim whose
observation preceded Stop remains an earlier acknowledgement. This consumes the
same receipt authority as report delivery, without changing tool authorization.

Claims can suppress a report still waiting to be submitted. A report already
submitted has the existing duplicate allowance; a failed store settlement leaves
the durable row available after restart. The claim map is transient coordination,
not ownership of a child or an alternative durable store.

## See the project's other chats

The chat that leads a project can call `list_threads`: each chat of its
project and whether it waits on the person, works, is idle or is archived.
`read_transcript` and `search_transcript` read one of them by its `threadId`.
Cedar decides each chat with `conversation.read_project`, which asks one fact:
which chat leads the project that chat is in. A project whose coordinator is
off has none. These are reads: they wake no agent, and a turn a report started
may make them too. The rules are in
[project view](../../design/features/agents/project-view.md).

## Message the project's other chats

In a turn another chat's message started, a report or a project notice,
`send_message` still works for the chat that leads the project, to the
project's other chats. Cedar decides each one with
`conversation.message_project`, from the same fact. `attach` is refused
there, and after more than ten turns in a row without the person the
answer is `waits_for_person`. The other thread tools stay refused. The rules are
in [project messages](../../design/features/agents/project-messages.md).

## Inspect the calling session

In a live agent turn, call `whoami({})` on `nessa-agents`. The relay binds
the read to the calling conversation. It rejects an override and checks
that the admitted execution is still active before returning. A CLI or
external MCP client supplies the target because its signed-in session can
have several conversations running at once.

```sh
nessa call sessions.getIdentity --params '{"sessionId":"00000000-0000-4000-8000-000000000001"}'
```

The result includes the chat ID and title when set, committed agent and
model, approval mode, and active execution ID when available. The selection
does not identify which upstream backend produced a particular reply.
`rootSessionId` and `parentSessionId` describe [fork ancestry](conversation-handoffs.md#transcript-access).
`delegatedBy` identifies a visible spawning conversation. A new delegated
thread can be its own fork root. For a shared chat, Cedar checks the
person using the share against each related conversation. Acting as the
owner in the source chat grants no access to its parent or children.

`project` names the project the chat is in, the chat that leads it and whether
that is this one. `ownerStartedTurn` says whether the owner started this turn.
Only the MCP tool answers these two.

`subagents` describes direct children on the first SDK ownership page,
including their Nessa IDs, titles, agent, model and open state. Open does
not imply running. Check `truncated` for a partial page and `ownershipKnown`
before treating an empty result as evidence of no children. Other chats
require their own read access. Tool guidance suggests ways to continue.
Each actual call still goes through its own admission checks.
