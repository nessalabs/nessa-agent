# Issues: following a project's issues and every project's counts

## User intent

The issues store owns every issue; the window keeps one copy of each
project's issues so the board, the list, the peek and the issue page can draw
them, and nothing else in the window keeps issue facts
([issues-view](../../../docs/state/services/desktop/workspace/issues-view.md);
#1540). A person who opens a project sees its tasks appear at once, then every
change, each task as it now stands. The board says Live only when it holds the
whole project, and takes no moves before that. After a lost connection it goes
on where it was. When the person loses access, the project leaves the screen.
When the store was restored, the window swaps in a fresh copy whole and never
paints an empty board.

The Issues sidebar shows every project's open count from one follow of every
project: whole lists, never a project the person may not read, nothing once the
follow is refused, and a list never cut to fit.

## Observations and assumptions

- [Following changes](../gateway/following.md) owns places, fresh starts, lost
  connections and trying again, for every followed thing. FOLLOW-025 and
  FOLLOW-026 say what a follow of issues tells, and to whom. The rules here are
  about what the window does with it.
- Every change a reader can see gives an issue a higher change number, taken
  inside the write that makes it. Issues are never deleted.
- A start holds open tasks and the ones closed after a time the window names.
  A task closed before that is told again only when it changes.
- A follow that was refused does not come back by itself.

## Requirements

- **IFEED-001**: A follow of a project brings its tasks and then every change, also those made while the first tasks were still on their way, so together they hold every open task exactly as it now stands.
  Required scenarios: a-start-and-its-changes-hold-every-issue
  Tier: pr
- **IFEED-002**: After a cut connection a follow goes on where it was: no task is told again that did not change, none goes back to an older state, and none is missed, also across gateway restarts.
  Required scenarios: dropped-connection-resumes-where-it-was
  Tier: pr
- **IFEED-004**: The follow of every project tells a whole list of open counts (Todo, Working, Review, Backlog) for every project the person may read that has issues; a new issue changes its project's count, and closing it takes it away again.
  Required scenarios: new-issue-is-counted-in-its-project
  Tier: pr
- **IFEED-008**: An issue in the window's copy is replaced only by the same issue with a higher change number, whatever brought it.
  Required scenarios: newest-wins
  Tier: pr
- **IFEED-009**: A first copy shows as it comes and is live only when it is whole. A later start replaces every card in one step, and every open task is read again.
  Required scenarios: first-copy-in-parts, a-new-start-replaces-all
  Tier: pr
- **IFEED-010**: The board takes moves only while its copy is live. While it waits it says why, when the gateway said so, until it is live again.
  Required scenarios: moves-only-while-live, says-why-it-waits, why-it-is-down
  Tier: pr
- **IFEED-011**: A refused follow drops the copy and says why. Late answers stay dropped, and nothing follows again by itself.
  Required scenarios: refused, access-revoked
  Tier: pr
- **IFEED-012**: A card has at most one move that waits, and only that move's own answer settles it.
  Required scenarios: one-move-a-card
  Tier: pr
- **IFEED-013**: An open task is read again when its card changed, keeps the newer of two reads, and a read that failed on an earlier follow changes nothing.
  Required scenarios: open-task-follows-its-card, a-late-failed-read
  Tier: pr
- **IFEED-014**: The board shows a change once. It keeps its tasks on screen through a cut, and while a restored store or a new follow brings a whole new copy, and never paints empty.
  Required scenarios: shows-a-change-once, goes-on-after-a-cut, a-restored-store, followed-again
  Tier: pr
- **IFEED-015**: The board follows again after a refusal only when that may pass, waits longer each time, and starts the waits over only after it stayed live.
  Required scenarios: asks-again-only-when-it-may-pass, longer-waits
  Tier: pr
- **IFEED-016**: The tasks inside a task are read again when the connection was lost on the way.
  Required scenarios: a-cut-child-read
  Tier: pr

IFEED-003 and IFEED-005 to IFEED-007 were about the paging and the resume this
window did itself. The follow's own models (FOLLOW-001 to FOLLOW-006) and
IFEED-014 took them over, and their numbers are not used again.

## Chaos envelope

- IFEED-001, IFEED-004: jitter on client connections (fault proxy delay), and
  slow store. Changes may arrive while the start is on its way.
- IFEED-002: client connection dropped and stalled through the fault proxy;
  gateway killed and restarted.

## Old checks mapped

| Old file | Outcome it asserted | Replaced by | Needs |
|---|---|---|---|
| stress-steps/issue.mjs | the project's feed, followed from before the hand-off, sends the issue again led by the new thread with the comments counted | IFEED-001 a-start-and-its-changes-hold-every-issue | gateway only |
| stress-steps/issueSidebar.mjs | a task made in a project is counted in Tasks and in its project from the owner-wide feed | IFEED-004 new-issue-is-counted-in-its-project (the drawn count, in Tasks only, is IBOARD-007) | agent.mock (a second project) |
| stress-steps/issueBoard.mjs | the board goes live | IFEED-001 a-start-and-its-changes-hold-every-issue (live itself is IFEED-009) | gateway only |

## Assumptions for Saurav

- None beyond the sources: every rule here restates a service doc.
