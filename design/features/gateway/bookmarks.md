# Feature: Bookmarks kept by the gateway

## User intent

Saurav, 2026-12-29: a place where every bookmark is listed, with folders, moved
by dragging, and an agent that can add, delete and arrange bookmarks with the
same calls the window makes.

Issue `#3198`. The window's side is [the Bookmarks page](../desktop/bookmarks-page.md).

## Observations and assumptions

- Bookmarks were a list in the window's own storage. An agent cannot reach that,
  and neither can a second window's gateway.
- Two windows and an agent can change bookmarks at once.
- An answer can be lost, and the request is then sent again.
- An agent that sorts bookmarks plans over the whole list and moves many at once.

## Decisions

- **Three calls, for everyone.** Read, change and follow. The page, an app on the
  client and the agent's tools give the same steps to the same code.
- **A change is a list of steps,** each one of add, rename, move and delete, made
  whole or not at all. A folder and what goes into it are one change, so a stop
  between them cannot leave half of a new order.
- **The one who adds names it.** An added item comes with its id, so a later step
  of the same change can use it.
- **A place is "in this folder, in front of that one".** It is not a number,
  because a number means another place once something else was moved.
- **An address is kept once.** Adding one that is there changes nothing, and the
  answer says which bookmark it is. Later steps that use the new id mean that one.
- **Deleting a folder deletes what it holds.** The record keeps everything that
  was there.
- **Bookmarks are a person's own.** They are not a team's and not a project's. An
  agent reaches them only in a turn their person started, in that person's chat.

## Who owns what

| Fact | Owner |
|---|---|
| Whether a tree is whole, and where a step may land | `nessa-bookmarks-core` |
| What a name and an address may be, how many are kept, what a list of steps does | `nessa-bookmarks` |
| Each person's bookmarks, their revision, and the record of changes | `nessa-bookmarks-store` |
| Whether an agent may reach them in this turn | Cedar, in `nessa-conversation`'s access policy |
| How they are read and changed from outside | `nessa-gateway-desk`, and the agent's tools in `nessa-server` on the same reading |

## Rules

- **BOOKMARKS-001**: Each person has their own bookmarks. They outlive a restart.
  Required scenarios: each-person-has-their-own-and-they-outlive-a-restart, bookmarks-are-what-was-asked
- **BOOKMARKS-002**: Whatever steps are made, each item is in one place, its folder exists and is a folder, and a folder is followed by all it holds. A kept list that is not so is refused, not repaired.
  Required scenarios: a-list-out-of-order-is-not-read, every-reachable-tree-is-whole
- **BOOKMARKS-003** [provable]: A folder never lands inside itself or anything it holds.
- **BOOKMARKS-004** [provable]: Folders go at most 8 deep, counted with what a moved folder holds.
- **BOOKMARKS-005**: A change is made whole or not at all, and a refusal says which step it was.
  Required scenarios: a-change-is-made-whole-or-not-at-all
- **BOOKMARKS-006**: Only http and https addresses without a name or password in them are kept. Each is kept once, and later steps of a change find the one that was there.
  Required scenarios: an-address-is-kept-once-and-later-steps-find-it, only-web-pages-are-kept
- **BOOKMARKS-007**: The same request again is answered as before and not made again. The same request id with other steps is refused.
  Required scenarios: a-repeat-is-answered-and-not-made-again
- **BOOKMARKS-008**: A change that names the revision it was planned on is refused when the bookmarks have moved since.
  Required scenarios: a-change-over-an-older-list-is-refused
- **BOOKMARKS-009**: Every change leaves a record with who made it, for whom, in which chat and turn when an agent did, its steps, and what each changed or deleted item was before. The record is written with the change or neither is.
  Required scenarios: the-record-says-who-and-what-was-there
- **BOOKMARKS-010**: At most 1,000 bookmarks and 200 folders are kept for a person. One more is refused and nothing is dropped.
  Required scenarios: one-more-than-the-most-is-refused
- **BOOKMARKS-011**: Who follows bookmarks is given all of them first and again after each change.
  Required scenarios: followers-are-woken-by-a-change, only-its-own-follow-is-opened, followed-from-the-client
- **BOOKMARKS-012**: An agent reads and changes bookmarks only in a turn its chat's person started. A turn a workflow or an event started is refused, even when it acts for that person.
  Required scenarios: an-agent-reaches-bookmarks-only-in-a-turn-its-person-started, a-turn-nobody-started-reaches-no-bookmarks, only-a-refusal-reads-as-not-allowed
- **BOOKMARKS-013**: An agent can make folders and file bookmarks into them in one call, and a refusal tells it the step.
  Required scenarios: a-refusal-names-the-step, an-agent-files-bookmarks-into-folders-in-one-call, filed-by-an-agent-seen-in-the-window-and-after-a-restart
- **BOOKMARKS-014**: A long list is read in parts of one revision. A part asked for after a change is refused. A step with something its kind does not take is refused.
  Required scenarios: a-long-list-comes-in-pages-of-one-revision, what-a-step-does-not-take-is-refused
- **BOOKMARKS-015**: Only the person themselves reads, changes and follows their bookmarks. A plugin, a guest, a visitor and a device with a grant are refused. The bookmarks' Cedar policy decides this from who asks, how they were admitted and whose bookmarks they are, for reading, changing and following alike, and a refusal by it is logged. When the policy gives no answer, nothing is shown.
  Required scenarios: only-the-person-themselves-is-answered, the-policy-admits-only-the-person-themselves, a-policy-without-a-name-is-refused

## Not here

Bookmarks of a team, bookmarks from another browser, undo from the record, and
the icon of a site.
