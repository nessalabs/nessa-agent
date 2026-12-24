# Publishing, sharing and a page's settings

## User intent

A person made an app or a doc with their agent and wants others to have it. They
press Publish, choose who can open it, and send a link. Later they come back to
see who is using it, bring out a new version, change who can open it, or delete
it. Nobody should be able to open more than the person meant, and the screen must
never say that something is done when it is not. The
[mock](https://claude.ai/artifact/EapuWRqJ8Jj4J6xq6pg6nw) shows every screen.

An agent may also ask to publish. Then the person sees in the chat what would be
published, where, and for whom, before anything leaves the computer.

## Sources

- What the screens read and change: [cloud-contract.md](cloud-contract.md),
  through `useHeld` and `PublishSource`.
- Which screen shows, and what the next step is:
  `src/desktop/publish/model/share.ts`.
- What goes on after its screen closed:
  `src/desktop/publish/application/sharing-press.ts`.
- Whether two versions need merging, and which version is offered: `updateStep` in
  `src/desktop/publish/model/building.ts`.
- The screens: `src/desktop/publish/ui`.
- Building together, drafts and merging:
  [building an app together](building-together.md). The Share box and the
  settings only say where its pieces show.

## Observations

- The Share box holds one read: the artifact's standing, the page's people and
  whether two versions clash. It holds one change at a time.
- However often an artifact or a page is opened in one window, there is one read and
  one open press for it: `useSharing` hands everyone the same one. The version
  list and the earlier copies read their own change number with their rows, so
  that a press is made over what the list showed. The box, its settings, the
  Builders tab, the merge and the delete question all take them from whoever opened
  them.
- The toolbar button, the box and the strip above an open draft share one read of
  the standing.
- Closing the question or the box does not take back a change that was already
  sent. `publish/application/sharing-press.ts` keeps it going without a screen,
  and tells how it ended when it ended badly and no screen shows it.
- "Going private" is one press that may take several changes: one for each person
  the owner leaves out, then the page itself.

```mermaid
stateDiagram-v2
    [*] --> open: Make public, link only or private is chosen
    open --> removing: Make private, someone left out
    open --> switching: Make private, nobody left out
    removing --> removing: removed, another is still on the list
    removing --> switching: removed, nobody left out is on the list
    switching --> done: the page is private
    removing --> stopped: refused, lost or put aside
    switching --> stopped: refused, lost or put aside
    stopped --> removing: Try again
    stopped --> switching: Try again
    stopped --> open: put aside
    note right of removing: closing the question or the box does not stop a change on its way
```

## Who owns what

| Fact | Owner |
| --- | --- |
| Whether an artifact is published, by whom it can be opened, its people | `PublishSource` |
| Whether a press is done, lost or refused | `cloud/model/held.ts` |
| A press whose screen was closed: what it still has to send, and who is told | `publish/application/sharing-press.ts` |
| Which screen a standing shows, and the next step to private | `publish/model/share.ts` |
| Who may change a page | the gateway, through Cedar; these screens show the same controls to a builder and say its refusal |
| Whether an agent may publish | the approval in the conversation, answered in its card |
| Whether this computer holds the account key, and how it gets it | `AccountKeyStep` in `account-key` |
| Words for a refusal | `publish/ui/refusal-words.ts` |
| Which page's settings the Library shows | the sidebar's view, in its `LibraryOpening` |

## Requirements

- **PAGEUI-001**: The box shows one screen for each standing: signed out, no username, at the limit, paused, not published, live, taken down or stopped. A page taken down comes back at the version people last saw. Signing in and choosing a username open Accounts for the computer that holds the artifact. An answer that has not come yet is not shown as "not published". A page that Nessa stopped says that a person looked at it and decided this.
  Required scenarios: stopped-by-a-person, sign-in-on-its-computer, people-not-yet, down-brings-back, every-standing, toolbar-label, standing-screens, not-read-yet
- **PAGEUI-002**: A first publish says where the page will be and who can open it before the press. An app starts open to everyone, and a doc starts with only the people added.
  Required scenarios: first-access, first-app, first-doc, address-faults, address-taken
- **PAGEUI-003**: Going private never lets in a person the owner left out. They are removed before the page is private, and a person invited meanwhile is kept. When the page went private somewhere else, a left-out person who is still on it is removed too, and nobody is removed when the page cannot go private. An app with shared content cannot switch between public and private yet, and the control says so before anyone is removed. Closing the question while a change is on its way lets it go on to private. It stops when a change is refused, when a lost answer is put aside or comes with no question open, when the page cannot be read after a step and no question is open, and when the page is gone, and it never starts again by itself.
  Required scenarios: press-in-every-order, press-is-for-its-page, closed-on-the-way, closing-that-stops-is-caught, question-ends-with-page, private-elsewhere, private-elsewhere-is-caught, removing-for-nothing-is-caught, shared-content-stays, every-order-to-private, private-first-is-caught, going-on-after-a-refusal-is-caught, going-on-after-put-aside-is-caught, make-private
- **PAGEUI-004**: Going public asks for the address and says that anyone can open it. Nothing changes until the person agrees.
  Required scenarios: make-public, asked-first
- **PAGEUI-005**: While a change is open the control shows what was pressed and takes no other press. A refused change goes back to what is true and says why. A lost answer says it may have happened and offers to try the same press again. The rules, people and versions of a page share one press, whatever tab it was made on. A lost press that is shown away from where it was made says what it was, can always be put aside, and is forgotten once the page shows how it ended. Closing a question puts a refused or lost press aside. A press that ends refused, lost or halfway while no screen shows it is told once, in a notice that names the page and what was asked. Each change names the state it was made over. When the page cannot be read again, the screen says so.
  Required scenarios: two-windows-on-one-page, told-after-closing, one-read, put-aside, settled-anywhere, one-owner, refusal-stays-behind, own-press-stays-own, one-press-per-page, refusal-stays-put, failed-reread, pressed-value, pressed-parts, shows-what-was-pressed, anyone-role-pressed, refused-goes-back, lost-offers-again
- **PAGEUI-006**: A newer version is never live by itself. The box says that people still see the old one until the person presses Update. Over someone else's version, merging comes first, and only the merged version is offered after it. An open draft shows above the app.
  Required scenarios: merged-over-stale-ready, down-with-newer, clash-first, draft-above-app, ready-version, updated
- **PAGEUI-007**: Deleting a page asks first in a dialog that names the page, says who is on it now and what is lost. It promises a copy only when there is one on this computer.
  Required scenarios: only-copy, delete-asks, delete-done, delete-other-artifact
- **PAGEUI-008**: A page's settings show who can open it, its people, its opens per day, and its versions, and lead back to the Library. Its lists are whole, and a list that repeats itself is refused. A page that is gone says so.
  Required scenarios: whole-lists, settings-tabs, visits-chart, go-back-version, earlier-copies, settings-gone, settings-place, settings-in-tabs
- **PAGEUI-009**: When an agent asks to publish, the card says what would be published, where, and who can open it. The Agents list says who can open it first. Publish allows that one request, and Not now and Change… publish nothing.
  Required scenarios: ask-in-agents, ask-card, ask-from-gateway, ask-update, ask-answers, ask-change, agent-asks-then-the-person-publishes-privately-opens-it-up-and-deletes, person-publishes-through-the-gateway-once
- **PAGEUI-010**: In the Share box, publishing for the people added or with a link, and making a page private or link only, first see that this computer holds the account key, through the account key's own step, on the computer that holds the artifact. Nothing is sent, and nobody is removed, unless that step ended as ready. The button says that it waits for the key meanwhile. A public page never asks for it. A gateway that still finds no key says so in words of its own, and an agent whose card was allowed without a key is told so.
  Required scenarios: key-wait-is-said, key-of-its-computer, publish-opens-the-key, key-put-off, private-asks-for-the-key-in-the-window, private-asks-for-the-key-in-the-window-webkit
- **PAGEUI-011**: Where a page can't be read or changed because the vault is locked, the note offers Unlock in place of Try again. Once the vault is open, a failed read is read again and a press whose answer was lost is sent again as the same press. A refused press is only put aside, so nothing is published until the person presses again. Putting the unlock off changes nothing.
  Required scenarios: unlock-to-read, unlock-after-a-press, unlock-and-retry, unlock-in-the-builders, unlock-in-the-window, unlock-in-the-window-webkit
- **PAGEUI-012**: An address that is being typed stays in its field while another tab of the box or of the page's settings shows.
  Required scenarios: typed-email-stays
- **PAGEUI-013**: A page can be open to anyone with its link. The box says what that means before the press, shows that link in place of the address, copies it whole, and shows it without its key. "New link" says first that the link people have stops working. When the link can't be read, the box says so and never offers the address in its place, because the address opens nothing. A link page offers no copies, and no opens, which the cloud counts only for public pages. Making the page public says that the link stops working.
  Required scenarios: first-by-link, make-link-only, new-link, link-ends-with-the-choice, link-not-here, a-page-opens-by-its-link-and-leaves-only-locked

## Alternatives

- Showing a change as done at once and undoing it when refused. A person could
  send a link that nobody can open, so the control only shows what was pressed and
  that it is still on its way.
- Making the page private first and removing people after. A person the owner left
  out would be let into the private page if a removal failed.
- One choice named "Anyone with the link" for a page with a guessable address. It
  promised more than it kept, so that choice is "Everyone" now.
- A second link that lets people join. The page's own link already does, so there
  is one link to send and one place that says what it allows.
- Moving a public page to another address. The cloud has no command for it, so the
  mock's Change button is left out until it does.

## Plan

1. `share.ts` and its exhaustive checks.
2. The frame, link, person and pick pieces, shared with the building screens.
3. The Share box, the settings page, the delete dialog and the chat card.
4. Their places in the artifact toolbar, the Library and the transcript.
