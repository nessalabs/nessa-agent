# Following changes

## User intent

Saurav, 2026-12-23, on the client and server SDKs: "build this safely the goal is
to maximally cover this decrease our build times and blat raidus for any change".
Following is piece W of that work (nessa-agent#2634).

A screen or a plugin that shows a chat, a list or an artifact wants its changes, in
order, for as long as it is on screen. Today it also has to notice a lost
connection, open again, remember where it was, and start over when the gateway no
longer has that place. Four screens each do this in their own way. After this, a
caller writes a loop and does none of it:

```ts
for await (const { start, changes } of client.issues.follow({ project }, { signal })) {
  if (start) board.clear()
  board.apply(changes)
}
```

## Observations and assumptions

- One WebSocket delivers messages in order, both ways, until it is lost. A lost one
  loses what was on its way.
- The gateway can restart and forget every follow. What it stored stays.
- A store can be recreated or restored, and old changes can be trimmed, so a place can
  stop counting. Of all stores, only issues get a new name on a restore today.
- What a caller may read of a thing can change, such as a project shared with them.
- A followed thing is one of two kinds. A log (issues, grants, a chat's events) has
  stored changes, each with a place. A picture (a chat's view, the agents, one
  artifact) only has a newest state, so one change can stand for many.
- A log can also tell facts that no stored change records, such as which chats run.
- A caller can be slower than the changes, or stop asking altogether.
- Access can end at any time.

## Decisions

- **One rule for every interruption.** What arrived stays in order after the last
  change the caller took. When that is used up, the follow opens again after it.
  Lost connection, slow caller and a gateway that let go share this one path, so it
  runs often and is tested once.
- **The source makes the place and is the only one that reads it.** A place is a
  short opaque text that comes with each change. An unknown, foreign or forgotten
  place is not an error: the source sends a fresh start.
- **The client numbers each open.** Changes that come before the answer already have
  an owner, and an open can be stopped before it is answered. This removes the
  client's store of unclaimed frames and its queue of opens for one thing.
- **A place counts for one history and one reach.** The source puts both in it: the
  store's name and what the caller may read. When either is different, the caller gets
  a fresh start. So a project shared with someone later brings its older issues too.
- **After a restore, every place stops counting.** The engine puts the stores' own
  random name, the store incarnation of the
  [deployment lease](../../../docs/state/services/gateway/deployment-leader.md), in
  front of every place and compares it before the source sees the place. A restart keeps
  that name. A restore makes a new one before it replaces the first database, so a
  second restore of the same copy counts as another one, and so does the rollback of a
  failed update. A store that can be replaced on its own, such as a file beside a
  database server, names its own history in its places, as issues do.
- **Every open gets a first answer,** also when nothing changed. It then has no
  `change` and no `more`. The state is `live` once that answer
  is complete and the caller took all of it. Changes made after that do not end it.
- **A log starts with a place.** Its first answer is a start, also when that is
  empty. Otherwise a caller that never got a change would open at the newest one again
  after a lost connection, and miss what came between.
- **A place grants nothing.** It comes from outside. The gateway limits its size and
  asks who may read at every open and around every read.
- **Everything a follow tells has a place, or is told whole at each open and in each
  fresh start**, before the part without `more`. The caller no longer sees a reconnect,
  so nothing may be lost in one. This holds for running and shared chats, and for an
  issue's source and counts. GitHub work has no whole state here. It is a notice to read
  again. It names the issues whose GitHub work changed last, each with a mark, so the
  client reads again only the ones whose mark is new to it.
- **A picture has no place.** It is sent whole at each open and replaces what waits.
- **The loop puts a start together, not the caller.** It yields `{ start, changes }`,
  with everything that waits at that moment, so a slow caller draws once for many changes.
  `start` means: drop what you hold. A caller that has shown a whole start gets the
  next one in one piece. A first start comes in parts, newest first, so a list appears
  from its first frame, and the state stays `opening` until it is complete.
- **An abort ends the loop quietly.** The caller asked for it, so nothing is thrown, and
  nothing is yielded after it. Only a first start can be half shown then, and the state
  said `opening`: the caller has part of a list it never had whole. A later start that is
  not complete is dropped before the caller saw any of it, so it keeps what it had. A
  caller that must tell an abort from an ending reads its own `signal`.
- **A start is sent by the source, not fetched by the caller.** The board's paging and
  `grants.page` are gone. `issue.page` also reads the tasks inside a task, which is no
  follow: that becomes a plain `issues.children` read.
- **A follow tells its state.** The step is pure, and one loop around it keeps the
  timers and the connection. `live` is told when the caller asks for the next change, so
  its screen already shows what it was given. `onState` gives `opening`, `live`, `catching up` or
  `waiting`, with the code when the gateway gave one. Screens show from it what they
  show today, such as "Trying again" or a board that refuses drags.
- **A connection that is gone for good ends the follow.** The client tells the loop why,
  for example that the person signed out or that it stopped trying to connect. The loop
  throws that after what waits, like a refusal. A lost connection that may come back is
  never thrown.
- **What the loop needs of a connection** is in `ports/follow-link.ts`: it tells at once
  whether it is up, and later each change. It may call back before `open` returns.
  `onState` is synchronous. It is not called for an ending, which the loop throws.
- **An open is answered at once, before any read.** It only says that the open is well
  formed and within the limit. It takes no request slot, and neither does a stop, so many
  follows can open together after a lost connection. Their reads
  take turns: each connection runs at most 4 at once, so 64 follows do not reach the
  stores together.
- **The gateway says whether to come back.** Everything after the answer arrives as
  `follows.ended`. `again` is true for what may pass, such as a busy store or a full
  queue, so the client has no list of codes. Only the client tries again; the gateway's
  own tries go. A refusal is an ending without `again`: access that ended, something
  deleted, `not_supported` for what was never set up, and `too_large` for a change that
  fits no frame. The loop throws only those, and an open that was turned down.
- **An ending always arrives.** `follows.ended` and the answers to opens and stops are
  written by a deadline, or the gateway closes the socket, as it does today. Otherwise a
  caller could stay `live` on a follow that is gone.
- **Access that ends is noticed within a minute,** also when nothing changes.
- **Two followers of one thing are two follows.** Each has its own place, and the
  client no longer needs a hub to share one. A connection has 64, whatever they
  follow. One more is refused with `follow_limit_reached`, which is thrown. The desktop
  can reach 15 beside its artifacts: 8 chats, which it keeps open on purpose, 2 chat
  lists, the agents and 4 issue feeds. 64 leaves clear room above that. The desktop goes on closing the oldest of its 8 chats, and follows
  only the artifacts on screen.
- **A change that was not written ends the follow with `again`.** The gateway never
  goes on past one, because when it was the newest, nothing later would show the loss.
- **Live docs are not a source.** `docs.*` is a two-way connection with its own log,
  places and catching up, owned by the sync engine. A second owner would be a copy.

- **Every caller follows the same way.** Our apps, another program, an agent and a plugin
  open the same methods over the same engine and limits. A right is asked beside it, never
  built into it: a caller with a plugin's key needs what the matching read needs, at the
  open and around every read. `grants.follow` stays with the person's own apps. Stopping needs no right.
- **A record's place is the list's cursor.** Deleting leaves no row, so it starts the
  follow again, as it does the list ([plugin records](plugin-records.md)).
- **On a connection with a plugin's key, calls run beside the follows,** one at a time and in
  the order they came. A call that waits long holds up no follow, and access that ends is
  noticed during one. 64 calls wait behind the one that runs; the next is refused as busy.

## On the wire

| Message | Fields |
|---|---|
| `issues.follow`, `sessions.follow`, `sessions.followView`, `turns.followView`, `sessions.followList`, `grants.follow`, `artifacts.follow`, `agents.follow`, `records.follow`, `workflows.followList`, `workflowRuns.followList`, `workflowRuns.followView` | `followId`, `after?`, and what to follow. Answers at once |
| `follows.stop` | `followId`. Always answers; stopping twice is fine |
| `follows.changed` | `followId`, `place?`, `whole?`, `more?`, `change?` |
| `follows.ended` | `followId`, `again`, and `refusal` when the caller may not go on |

`whole` marks the first part of a fresh start. `more` says that the source had more to
tell when it read this part, so a start is complete at the first part without it.
A `followId` counts in its own connection only. The gateway limits its length and
refuses one that is in use. The contract names each follow method's type of change.

A change does not name the one before it. Messages of one connection arrive in order
or not at all, and such a check would miss the loss of the newest one.

## What the gateway asks of a source

```rust
#[async_trait]
pub trait Followed: Send {
    type Caller;
    type Change: Serialize;
    async fn changed(&mut self) -> Woken;
    async fn read(&mut self, caller: &Self::Caller, after: Option<&Place>) -> Result<Read<Self::Change>, NotRead>;
}
```

This port and the engine are the crate `nessa-gateway-follows`. It names no socket, store
or method. `Access` asks who may read, and `Writer` writes a frame and says whether it did.

A source watches from the moment it is made. `changed` returns once something may have
changed since it last returned, dropping the wait loses no notice, and only `changed`
takes one, so a change during a read leads to another read. A place that no longer counts
gets a start, never an error.

`read` answers what it found, and the engine makes the frames of it, so no source can give
a wrong `whole` or `more`:

- `start`: what the caller holds no longer counts.
- `changes`, each with its place. Only in a start may one have none, when a caller can't
  go on from there.
- `then`: read on from a place at once, or rest. A rest has the newest place, every fact no
  stored change records, and `look_again`, a time until the next read for facts nobody
  announces. Each fact is one whole answer, such as every running chat, also when there
  is none. Only those that differ from what was told last are told
  again. One too long for a frame, such as many shared chats, comes in parts that say which
  part they are, and of how many.

A picture, and a list without places, is a start at every read. It is told only when it
differs from the last one told, and so are the facts. So a change holds nothing that
differs at every read, such as the time now. A place that moves without a change to tell,
as when a chat's events are filtered, is told once a minute. A read may also renew
what the source watches, as the list does when a person joins a group.

Beside the sources, the engine asks this of the socket. A write says whether the frame was
written, was not in time, or fits no frame. An outlet that is dropped takes back what was
not begun. An id may be used again while its last outlet is still ending, so the two are
told apart. A stop may let a frame that is on its way through; the client drops it by its
id. A source that panics still ends its follow, with `again`.

The engine owns the rest once: the request slot, asking who may read before and
after, one change on its way, the time limit for writing it, the timer for
`look_again`, the pause that gathers a list's changes and the end. A
source has no socket and no clock. That a focused window keeps a live route to a
peer's chat stays with the window's focus owner, which already counts who shows what.

| Followed thing | Kind | Where it is today |
|---|---|---|
| The agents | picture | done: `crates/nessa-gateway-machines/src/agent_programs/follow.rs` |
| One artifact | picture | done: `crates/nessa-gateway-work/src/following/artifact.rs` |
| Issues of a project, or of all | log, plus source, counts and GitHub work | done: `crates/nessa-gateway-work/src/following/issues.rs` |
| Grants of a paired gateway | log | done: `crates/nessa-gateway-people/src/chat_grants/follow.rs` |
| The chat list | log of rows, plus running chats and shared chats | done: `crates/nessa-gateway-sessions/src/following/list.rs` |
| A chat's view | picture | done: `crates/nessa-gateway-sessions/src/following/view.rs` |
| A chat's events | log | done: `crates/nessa-gateway-sessions/src/following/events.rs` |
| Workflows, the runs of one, and one run | pictures | done: `crates/nessa-gateway-work/src/following/workflows.rs` |

What each keeps, moves or drops:

- **Issues.** What to follow includes how far back closed tasks go (`closedSince`), so
  a start does not send every closed task there is. Its places hold where the caller is,
  up to where old closed tasks were left out, `closedSince`, which projects it may not
  read and the store's name. Counts are read again every minute through `look_again`.
- **The chat list.** A place names a mark for each catalogue the person reads, so a
  different set of catalogues is a fresh start. It begins with a short sum of who reads
  which catalogues. A person may be in so many groups that the marks don't fit in 320
  bytes. Such a place counts in one follow only. A paired reader is told only what it was
  granted, so its sum also holds its grants, and a change of them is a fresh start. The sum
  also names the rules the gateway was built with, so an update that changes who may see
  what starts everyone afresh. What
  runs and the shared chats are facts, and are told before the rows, so a running chat is
  never shown as idle first. A chat that moves to another catalogue is told as its row, not
  as gone. The page [follow-list](../../../docs/state/services/gateway/follow-list.md) has
  the details.
- **A chat's view.** It is told whole each time it differs. While a long history is still
  read in, the frame has `more`, and a client that showed the whole chat waits for the one
  without it. It no longer carries `artifact.changed`: an open artifact has its
  own follow. The page [follow-view](../../../docs/state/services/gateway/follow-view.md) has
  the details.
- **A chat's events.** Without `after`, a follow begins with an empty start at
  the newest event. `from: "first"` begins at the first one, and `kinds` tells only those.
  `from` counts only while the caller has no place. When the place stops counting, the
  follow starts afresh, at the first event with `from: "first"` and otherwise at the newest
  one. The caller sees a start, so one that must not miss an event learns that it did.
  An event is told only once it is saved whole, and following opens no agent. A chat whose
  store keeps no events, whose first events were trimmed, or whose history has a hole, ends
  the follow for good, each with its own code.
- **Grants.** `livePage` in the old answer chose a way to read records. It is no
  part of following and is gone: a gateway that does not offer that way refuses it when
  it is asked for, and the reader goes on with the ordinary one.

## States and order

| State | Input | Then |
|---|---|---|
| Opening, live | A change | It waits for the caller |
| Opening, live | A fresh start or a picture | It replaces what waits |
| Live | No room for another change | Stop; catch up |
| Opening | No answer in time | Stop; catch up, after a pause |
| Opening, live | Ended, with `again` | Catch up, after a pause |
| Opening, live | A refusal | The caller takes what waits, then it is thrown |
| Opening, live, catching up | Connection lost | Wait for it; what waits can still be taken |
| Catching up | Nothing waits any more, connected | Open after the last change taken |
| Any | The caller leaves, or its signal aborts | What waits is dropped; stop on the gateway |
| Any | A frame with another number | Dropped |

The pause doubles from 250 ms to 10 s, less up to half by chance so that not all
follows come back together, and starts over once a follow has been live for
10 s without a break. The formula is `backoffMs`, shared with the connection. There is none after a slow caller, who sets the pace. Reconnecting belongs to
the connection, not to a follow.

Room is 16 changes. A start counts once however many parts it has, and so do the facts
without a place that come before an open's first part without `more`. The caller holds
all of a start in the end, so the memory for it is what showing the thing takes anyway.
Only a start cut many times over holds its facts more than once until it is complete.
Each part costs `O(1)`, and a take costs `O(n)` in the changes it gives.

## What this replaces

Each page below stays the owner until its source moves. The change that moves it
retires the page and its model, or cuts them down to what is left.

| Page | When | What is left |
|---|---|---|
| The opens and unclaimed frames of `client-subscriptions` | All sources moved | Nothing: the page is gone |
| `desktop-workspace-issues-view`, without its model; its two neighbours for the store's history and the counts are gone | Issues moved | The board: what it paints, and moves made while it waits |
| `gateway-list-feed`, now `gateway-follow-list` | The list moved | Which rows a read tells |
| `ListFirstRows`, without its model | The list moved | That the window shows a list from its first part |
| [Record subscriptions](../../../docs/design/record-subscriptions.md) | All sources moved | What a chat's view holds, and how the window and the panel show it |

## Requirements

- **FOLLOW-001** [model]: Across lost connections, slow callers, forgotten changes, replaced stores and lost access, a caller gets every change once and in order from the last one it took, or one fresh start when that place no longer counts; no more waits than there is room for, and once things calm down it holds the newest change or was refused.
  Model rules: gateway-follow#NoGapAndNoRepeat, gateway-follow#NothingLost, gateway-follow#OneStartPerLoss, gateway-follow#Bounded, gateway-follow#NeverStuck
  Tier: pr
- **FOLLOW-002** [model]: Nothing is read for a caller after its access was taken away, only a refusal is thrown, and it is thrown after the caller took what came before it.
  Model rules: gateway-follow#NothingReadAfterRevoke, gateway-follow#OnlyARefusalIsThrown, gateway-follow#ThrowsLast
  Tier: pr
- **FOLLOW-003** [model]: A fresh start sent in parts while its rows change, also across a cut, is complete only when it adds up to what is stored at one moment, and a caller that has shown a whole start never shows part of a later one.
  Model rules: gateway-follow-start#AStartIsOneMoment, gateway-follow-start#ShowsHalfOnlyAtFirst, gateway-follow-start#NothingMadeUp, gateway-follow-start#NeverStuck
  Tier: pr
- **FOLLOW-004** [model]: Follows on one connection, also of one thing, stay apart: each caller takes only its own changes, a stop frees its place before the next open needs it, and the gateway follows nothing for an open that was given up.
  Model rules: gateway-follow-places#ServesWhatIsFollowed, gateway-follow-places#AlwaysAPlace, gateway-follow-places#OnlyMyChanges
  Tier: pr
- **FOLLOW-005** [model]: The gateway misses no change between watching and reading, lets a follow go when a change could not be written, drops what it read when access ended meanwhile, and notices ended access on a quiet follow.
  Model rules: gateway-follow-batch#NothingMissed, gateway-follow-batch#NothingReadAfterRevoke, gateway-follow-batch#NeverStuck
  Tier: pr
- **FOLLOW-006** [model]: A fact that has no place, such as a running chat, is told whole on every open and in every fresh start, so a change made while the caller was away is not missed.
  Model rules: gateway-follow-live#NeverAhead, gateway-follow-live#NeverStuck
  Tier: pr

- **FOLLOW-007**: The client's pure follow ends up to date, refused or left in every state it can reach, with places in every part of a start or only at its end; it waits for no more than its room, says `live` only for a complete copy, gives a later start in one piece, and also the first when the caller already shows a whole copy, goes on inside a start that was cut, and waits longer after each ending. Each step says whether more of the same read is coming, and the end of a read is told also when nothing else is.
  Required scenarios: every-state-with-places, every-state-with-room-for-two, every-state-with-late-places, slow-caller, every-state-with-empty-ends, cut-start, longer-waits, shown-before, says-more
  Tier: pr
- **FOLLOW-008**: Leaving the loop by `break`, `return`, `throw` or from inside `onState` stops the follow once, also before the first answer, and leaves no timer, listener or open follow. A loop nobody reads asks for nothing.
  Required scenarios: leaving-once, leaving-during-a-pause, never-read, leaving-from-on-state
  Tier: pr
- **FOLLOW-009**: An abort ends the loop without throwing. Nothing that waited is given after it, and a later start that is not complete is never shown.
  Required scenarios: abort-before-reading, abort-in-first-start, abort-in-later-start, abort-with-changes-waiting
  Tier: pr
- **FOLLOW-010**: `live` is told only when the caller comes back from a complete copy. A lost connection is told at once, also while the caller is busy. What `onState` throws ends the loop and is thrown from it.
  Required scenarios: live-after-showing, waiting-told-at-once, reasons-change, read-ahead, on-state-throws, lost-while-waiting
  Tier: pr
- **FOLLOW-011**: The loop opens again after a pause that grows with each ending, also for an open that is never answered, takes chance into each pause, starts the pauses over only after ten seconds live without a break, waits for a first connection, and throws a refusal once, after what came before it.
  Required scenarios: again-after-a-pause, not-all-together, steady-starts-over, unanswered-open, slow-caller, cut-later-start, told-while-opening, refused, offline-start
  Tier: pr
- **FOLLOW-012**: Whatever order changes, reads, lost connections, endings, unanswered opens and a replaced store come in, the caller holds only what was once stored, and ends with exactly what is stored now.
  Required scenarios: seeded-orders
  Tier: pr
- **FOLLOW-013**: The loop leaves nothing and never hangs when the connection misbehaves: an open that ends before it returns, a call that throws, a stop that brings other news, late frames of an earlier open, or a connection that is gone for good, whose reason is thrown after what waited.
  Required scenarios: ends-at-once, gone-for-good, throws, clock-throws, refused-unwatch-throws, lost-by-stopping, stop-leaves-again, late-frames
  Tier: pr
- **FOLLOW-014**: A follow gets a start and then each change, each with its place, and one answer at once when nothing changed. A place that moves without a change to tell is told within a minute.
  Required scenarios: a-start-then-each-change, a-first-answer-without-changes, a-place-moves-without-a-change-to-tell, a-busy-place-is-told-within-a-minute, a-burst-with-nothing-to-tell, a-burst-that-ends-with-nothing-to-tell, a-long-way-with-nothing-to-tell
  Tier: pr
- **FOLLOW-015**: Only a place this gateway gave counts. One from before a restore gets a fresh start.
  Required scenarios: only-places-this-gateway-gave-count, a-place-of-the-gateway-before-a-restore
  Tier: pr
- **FOLLOW-016**: Every source passes one set of tests. Each change wakes it, also one made during a read or after a wait that was dropped. With places, it tells each change after one, in order, and a foreign place, a replaced store or another reach starts afresh. Without places, it is told whole and reads the same while nothing changes.
  Required scenarios: fake-log, fake-log-with-places-of-one-follow, fake-whole
  Tier: pr
- **FOLLOW-017**: The facts, and a thing without places, are told when they differ from the last ones told, also when nothing is left of them. A fact that stayed as it was is not told beside one that changed. What a read tells of the facts comes before its changes. Every fact is told again with a fresh start.
  Required scenarios: facts-are-told-when-they-change, a-fact-that-stayed-is-not-told-again, a-whole-list-is-told-when-it-differs, a-fresh-start-tells-every-fact-again
  Tier: pr
- **FOLLOW-018**: Whatever stops a follow is said to its caller: a closed or failing source, a read or a write that takes too long, a change that fits no frame, a place too long to come back, changes without a place or a start, and a source that panics.
  Required scenarios: how-a-follow-ends
  Tier: pr
- **FOLLOW-019**: A follow asks each minute whether its caller may still read, when it is quiet and while it writes a long start. It reads again when the source asked for that, and gathers changes before one read when the source wants it.
  Required scenarios: a-quiet-follow-notices-ended-access-within-a-minute, a-long-start-notices-ended-access, slow-reads-hide-no-ended-access, reads-again-when-the-source-asks-for-it, never-looks-without-a-pause, gathers-changes-before-one-read
  Tier: pr
- **FOLLOW-020**: A connection has 64 follows and four reads at once. A follow that has to wait before it can read gives up its turn to the others. An id is used by one open follow, a stop or an ending frees its place, and all of them end with the connection.
  Required scenarios: a-stop-frees-its-place-and-follows-stay-apart, a-follow-that-reads-later-holds-up-no-other, a-follow-that-ended-frees-its-place, a-closed-connection-opens-nothing, four-reads-at-once, an-id-and-a-place-have-one-size-everywhere
  Tier: pr
- **FOLLOW-021**: In every order of changes, ended access and a lost frame around each step of a read, the caller gets no gap, no repeat and nothing from after its access ended, and ends with the newest change or an ending.
  Required scenarios: any-order-of-changes-refusals-and-lost-frames
  Tier: pr
- **FOLLOW-022**: Whoever may list the agents can follow them, and no one else. They are told as `agents.list` answers them, and again when that answer changes, also after cut connections and gateway restarts. Each open begins with the whole answer, so a caller hears an unchanged one again only when it had to open again. A gateway that lists no agents says so for good; one that can't list them just now asks to follow again.
  Required scenarios: the-agents-keep-what-every-source-promises, as-they-are-listed-and-again-only-when-they-change, changed-agents-leave-the-chat-list-alone, whoever-may-list-the-agents-may-follow-them, access-that-is-taken-away-ends-the-follow, read-as-they-are-listed, agents-that-can-not-be-listed-now-are-asked-for-again, a-gateway-without-agents-says-so-for-good, many-followers-read-the-agents-in-turn, agents-across-cuts-and-restarts
  Tier: pr
- **FOLLOW-023**: On a real connection, follows share the writer and the event numbers with everything else. An ask is answered without a request slot. A slow client gets the newest instead of each step, one that takes nothing is told to follow again, and one that asks without listening loses its connection.
  Required scenarios: review-notices-and-follows-share-one-numbering, a-stopped-follow-says-nothing-more, a-slow-client-gets-the-newest, a-client-that-takes-nothing-follows-again, a-follow-ends-with-its-connection, a-bad-ask-and-one-follow-too-many-are-refused, who-asks-and-never-listens-loses-the-connection
  Tier: pr
- **FOLLOW-024**: The client's real link passes the tests of the pretend one that the loop is checked with. It goes on from the last place taken, and throws an open that was turned down, a refusal, and what it cannot read, which it also stops at the gateway.
  Required scenarios: real-and-pretend-link, on-from-the-last-place, turned-down, refused, unreadable, closed-or-too-large, not-sent, sending-throws, strange-events
  Tier: pr
- **FOLLOW-025**: A follow of one project's issues, or of every project's, tells each issue as it stands, moved also by a comment or a sub-task. A start leaves out issues closed before the time the caller names, and those are told when they change. The source's own places still count after a restart, and not in another store. A follow of one project tells the owner its source with the provider that can be chosen for it, each reading of a provider's board and the issues whose GitHub work changed last. A follow of every project tells the counts, and only what the person may read. A source that can't be read is told as unreadable, keeps nothing else back and is looked at again after a minute, and so is a provider the gateway can't say anything about. The tasks inside a task are a plain read in pages.
  Required scenarios: the-tasks-of-a-project-keep-what-every-source-promises, the-tasks-of-every-project-keep-what-every-source-promises, ten-thousand-tasks-come-whole, tasks-go-on-after-a-restart-and-start-over-in-a-new-store, old-closed-tasks-are-left-out-of-a-start-and-told-when-they-change, a-task-moves-with-its-comments-and-its-sub-tasks, a-follow-of-every-project-counts-and-shows-only-what-the-person-may-read, counts-of-as-many-projects-as-there-can-be-fit-one-frame, what-nobody-announces-is-looked-at-each-minute, the-owner-is-told-the-projects-source-and-its-github-work, a-source-that-can-not-be-read-keeps-nothing-else-back, a-task-s-sub-tasks-are-read-in-pages, a-null-is-no-answer-to-what-to-follow, read-in-the-client, sub-tasks-in-the-client
  Tier: pr
- **FOLLOW-026**: Whoever may read a project's issues can follow them. A project shared with a person is told with its issues but neither the source nor GitHub work; an owner's phone is told all of it, as its owner is. Access that ended, also to a project where nothing changes, and a gateway without issues, end the follow for good. When the gateway can't learn what it may tell, it asks to follow again.
  Required scenarios: a-shared-project-tells-its-tasks-but-not-its-source-or-github, an-owner-phone-is-told-the-source-and-github-as-its-owner-is, an-owner-phones-follow-ends-once-the-phone-is-no-longer-its-owner, a-follow-that-can-not-learn-what-it-may-tell-is-asked-for-again, a-gateway-without-tasks-says-so-for-good
  Tier: pr
- **FOLLOW-027**: Places carry the name of the gateway's stores. It stays through a restart, and every restore makes a new one before it replaces the first database, also a second restore of the same copy and the rollback of a failed update.
  Required scenarios: places-carry-the-stores-name, every-restore-renames-the-stores-before-it-replaces-one, a-rollback-renames-the-stores
  Tier: pr
- **FOLLOW-028**: A paired gateway follows what is shared with it; the owner's own app and phone can't. It is told each session shared with it now, and then each grant that is given, changed or taken away, for as long as it is let in. A place goes on after a cut. One from another log, ahead of the log, or older than the last 1,024 changes, gets a fresh start. The gateway that follows takes a start whole, with the newest word on each session, and keeps no more than 512 KiB waiting.
  Required scenarios: the-store-tells-what-is-held-and-then-each-change, a-place-the-log-no-longer-reaches-starts-over, what-is-shared-with-a-gateway-keeps-what-every-source-promises, a-paired-gateway-is-told-each-grant-and-goes-on-after-a-cut, only-a-paired-gateway-follows-and-only-while-it-is-let-in, a-start-in-parts-is-taken-whole-and-with-what-came-after-it, a-later-start-drops-what-waited, an-ending-comes-after-what-was-whole-and-drops-the-rest, what-cannot-be-kept-or-come-back-is-a-broken-connection, the-newest-of-one-grant-is-what-waits, a-start-past-what-may-wait-keeps-no-place
  Tier: pr
- **FOLLOW-029**: Whatever order grants, fresh starts and copies of their sessions come in, the gateway that follows drops a session as soon as its grant is gone, keeps the place only once every session told before it is copied, and ends with exactly what is shared now. A refusal is told to its caller, so the pairing is asked about at once.
  Required scenarios: any-order-of-grants-and-copies-ends-with-what-is-held-now, a-refused-follow-of-grants-is-the-callers-to-see, a-revoke-during-the-first-copy-is-taken-before-the-next-chat, a-chat-the-first-copy-finds-gone-is-not-written-back, a-fresh-start-drops-a-chat-only-the-catalogue-saved, a-fresh-start-keeps-the-mark-of-a-deleted-chat, a-grant-that-keeps-changing-does-not-hold-up-the-first-copy, shared-chats-are-right-after-restarts-on-either-side
  Tier: pr
- **FOLLOW-030**: Whoever may list chats can follow the list, active or archived. A start tells every chat once, newest first and in parts, and after that only the chats that changed or left, also on another connection that goes on from a place. A chat that moves between two catalogues of the follow stays listed. A device is told only the chats it was granted, also of those that moved to somebody else, and starts over when its grants change. A wake that changes no row tells nothing, and a chat that is not on this list, such as an active one beside the archive, is told as gone once at most. Each change has a place of its own, so a slow caller always gets further.
  Required scenarios: the-list-keeps-what-every-source-promises, the-list-of-a-paired-device-keeps-what-every-source-promises, a-client-goes-on-from-its-place-on-another-connection, archived-chats-leave-one-list-and-join-the-other, a-rename-reaches-the-list-and-the-view, a-wake-that-changes-no-row-tells-nothing, a-long-list-comes-in-parts-then-only-what-changed, a-grant-changes-what-a-paired-device-is-told, a-chat-that-moves-to-a-team-and-back-stays-listed, a-device-is-told-which-of-its-chats-moved-away, a-chat-that-is-not-on-the-list-is-told-once-at-most, the-list-across-cuts-and-restarts
  Model rules: gateway-follow-list#Converges
  Tier: pr
- **FOLLOW-031**: What runs is known before the rows, and is told as it starts and ends. A running reply costs a few reads of the list each second and not one for each piece. Whether the person may see the chats other gateways share is asked at every read.
  Required scenarios: who-sees-shared-chats-is-asked-at-every-read, one-read-answers-every-wake-before-it, shared-chats-that-can-not-be-read-are-asked-for-soon, every-start-says-what-time-it-is, what-runs-is-told-as-it-starts-and-ends, what-runs-is-known-before-the-rows, a-running-turn-costs-a-few-reads-of-the-list
  Tier: pr
- **FOLLOW-032**: The client checks what the list tells and puts it together in one place, for the window, the panel and the tests: rows, what left, what runs and what is shared, each whatever order they come in. What one read tells is shown at once, so no chat leaves the window or comes back halfway through it. Chats shared from elsewhere stay when they can't be read.
  Required scenarios: read-in-the-client, held-in-the-client, one-read-is-one-step
  Tier: pr
- **FOLLOW-033**: Whoever may read a chat can follow its view, also through a grant on a paired device or gateway. Each view is whole. A save, a live fact such as a waiting approval, a new title or a closed agent leads to another one, and many of them while a frame is written lead to one. Following opens no agent. Access that ended, a deleted chat and a chat that never was end the follow for good, and nothing is read after it. A client that has shown the whole chat is not taken back to part of it, nor to an older view, also when a copy of another gateway's chat starts over. After a restore from an older copy the chat counts as another one. A follow doesn't wait for an agent that is opening. Access is asked for again at least once a minute while nothing changes. A read that got no further waits for the next change.
  Required scenarios: a-chats-view-keeps-what-every-source-promises, never-taken-back, a-quiet-view-ends-within-a-minute-of-its-share, a-read-that-got-no-further-rests, a-restored-chat-is-another-one, an-opening-agent-is-not-waited-for
  Model rules: gateway-follow-view#NeverBack, gateway-follow-view#Settles
  Tier: pr
- **FOLLOW-034**: A view that differs only in what no person sees, its revision and the time it was read, is not told again.
  Required scenarios: the-same-view-is-told-once
  Tier: pr
- **FOLLOW-035**: A chat's events are told in the order they were saved, each once and each with its place, from the first one when the caller asks for that. A follow that was cut goes on after the last one taken, and each step says its place, so a caller that keeps it can go on in another process. The client checks each event as the contract describes it.
  Required scenarios: a-chats-events-keep-what-every-source-promises, events-are-told-from-the-first-and-go-on-after-a-cut, read-in-the-client
  Tier: pr
- **FOLLOW-036**: Without `from`, only events saved from then on are told, and with `kinds` only those. What is saved between two of them moves the place and tells nothing. An open with an empty, repeated or unknown kind, or an unknown `from`, is turned down before anything is read.
  Required scenarios: without-from-only-new-events-of-the-asked-kinds-are-told, long-text-between-two-events-is-passed-over-quietly, an-ill-formed-open-is-turned-down-before-any-work
  Tier: pr
- **FOLLOW-037**: A place in another chat's events, or in a history that is gone, starts afresh.
  Required scenarios: a-place-of-another-history-starts-afresh
  Tier: pr
- **FOLLOW-038**: Events are told only while the caller may read the chat. A grant that is taken away ends the follow for good before the next event.
  Required scenarios: events-are-told-only-while-the-chat-may-be-read
  Tier: pr
- **FOLLOW-039**: A store that is full is asked again a few times and then ends the follow with `again`. One connection keeps the read-up history of only a few followed chats, however many it follows; the rest read theirs again at the next event. A store without events, trimmed first events, a hole in the history and an event too large to tell each end it for good with their own code.
  Required scenarios: a-full-store-is-asked-again-and-a-gap-ends-the-follow, many-event-follows-hold-only-a-few-histories
  Tier: pr
- **FOLLOW-040**: While the gateway is killed and started again and connections are cut or stall, with turns running in several chats, every follower ends with exactly the saved messages and events, no event is told twice, and events never start over.
  Required scenarios: chats-across-cuts-and-restarts
  Tier: pr
- **FOLLOW-041**: A caller with a plugin's key follows only what its rights let it read, and never the grants or the chat list. The right is asked at the open and around every read, so nothing is read after the right is turned off or the plugin is removed or blocked.
  Required scenarios: a-plugin-follows-only-what-its-rights-let-it-read, a-plugin-follows-no-chat-it-may-not-read, a-plugin-no-longer-let-in-is-told-nothing-more, a-right-turned-off-ends-the-follow, a-plugin-names-an-artifacts-chat
  Tier: pr
- **FOLLOW-042**: Whoever holds a plugin's key and may read its records can follow them, with or without a page. Each write is told, also one an agent made, with the chat it came from. A place is the list's cursor, and a deletion starts the follow again.
  Required scenarios: a-plugins-records-keep-what-every-source-promises, a-plugins-page-is-told-what-itself-and-an-agent-write, a-deletion-starts-again-and-a-stop-tells-nothing-more, records-in-every-client, a-program-is-told-what-an-agent-writes, a-page-is-told-what-an-agent-writes
  Tier: pr
- **FOLLOW-043**: A call on a connection with a plugin's key holds up no follow, and calls keep their order. Access that ends during a call ends both.
  Required scenarios: a-call-under-way-holds-up-no-follow-and-calls-keep-their-order, a-blocked-plugin-ends-while-a-call-is-under-way
  Tier: pr
- **FOLLOW-044**: A plugin follows the issues that `issues.list` lets it read: its own project's, or with `issues.read.everywhere` any project's on the same owner's board. When the plugin's own project goes, or moves to another owner, its follows of that board end. It is told neither the source nor GitHub work.
  Required scenarios: a-plugin-follows-the-tasks-of-its-own-project-and-no-other, a-plugin-with-no-project-follows-no-tasks, a-plugin-that-lost-its-project-follows-no-other, a-board-that-can-not-be-looked-up-is-no-denial
  Tier: pr

The model's own runs are replayed on the same code in `scripts/state-docs/replays/follow.mjs`.

The checker also holds each model's `Arrives`, which rules out going round without end. It
is not cited above, because the checker cannot show a broken version of such a rule.

The rules below get their numbers with the code that proves them.

| Comes with | Rule | Check |
|---|---|---|
| Phone | The iPhone app follows through one loop of its own, with these rules | In nessa-ios |

## Order of the work

1. These models and this contract.
2. The pure follow in the client, then `follow` over it with a fake wire.
3. The engine and `Followed` in the gateway, with the fake source and its tests.
4. One source at a time, each with:
   - its reads, with the index they use and their `O(...)`. Issues need changes within a
     bound, newest first. The chat list reads all catalogues once for a start
     and gives no place until its last part, in the order the list is shown.

   The order is: agents, one artifact, issues, grants, the chat list, a chat's
   view, a chat's events. Each moves its callers and deletes its old methods in one
   change, the phone's and the paired gateway's Rust reader included. The last two
   come after the session record reader has its own crate (piece R).
5. The evaluation scenario runs from the first source on.
