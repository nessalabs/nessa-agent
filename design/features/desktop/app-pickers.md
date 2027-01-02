# An app asks the person for a folder, a model, an account or access

## User intent

Saurav, 2026-12-26: "the model picker, we should make it what we have in our
composer, so we don't need to update several places", and agents and apps should
be able to show "a Finder-like" picker when they ask for a place: "show it as a
modal", with a new folder that appears in the list as in Finder, and the computer
chosen "at the bottom corner in a drop down".

Saurav, 2026-12-28, on an app that needs Boat, Modal or Lambda: "show me the option
to sign in ... there itself", instead of telling a person to find it in Settings.

Issue: [#2951](https://github.com/nessalabs/nessa-agent/issues/2951).

## The pieces

| Piece | What it does alone |
|---|---|
| [A computer's folders](../gateway/machine-folders.md) | One gateway lists, searches and makes folders for its owner |
| The folder window (`src/desktop/folder-picker/`) | Shows the folders of the computers this window is connected to, and answers with one |
| The composer's model picker (`src/desktop/ui/catalogue-model-picker.tsx`) | The one list of models, with stars and thinking levels |
| Connecting an account (`src/desktop/settings/ui/connect-account.tsx`) | Signs in to Boat, or takes a Modal or Lambda key, with the dialogs Settings uses |
| [The permission guide](../host/permission-grant.md) | Opens the list in System Settings and has the person drag the app into it |
| `pick`, on the page's `nessa` | A page asks for one of the four and is told what the person chose, or null |

A page draws none of them. It never learns what else was in the list, only the choice.

## Decisions

- **A choice gives no access.** A path that comes back is words the person chose.
  Whoever uses it later is checked by its own owner, such as a new project or a
  [linked folder](../agents/linked-folders.md). So asking needs no permission of
  its own.
- **An account is connected in Nessa, never in the page.** The page names the
  service and hears that it is connected. The key or sign-in goes from Nessa's own
  dialog to the vault, so no page ever holds one. What the page may do with the
  account is still the gateway's to decide, such as `compute.change.everywhere`.
- **One that is connected already is answered at once**, so a page can ask before it
  goes on without looking first.
- **Access on the Mac follows a right.** A page names what it needs, and Nessa asks
  only while the plugin has a right that can’t be used without it. So a page
  never asks for access that has nothing to do with it, and it is asked for once, by
  what needs it. Rejected: asking by itself after a plugin is added, because only the
  plugin's server knows whether something is missing.
- **Only a press asks.** As with [a tab](app-tabs.md), each press in the page lets
  it ask once. This is about the person's attention, so the window owns it.
- **The window makes no new folder before it has a name.** New folder shows a row
  with its name being typed. Enter, or going elsewhere, makes it, and only then does
  the window go there. Escape and Cancel while it is being typed leave nothing behind; one that is being made already stays. One is named at a time.
- **It looks like Finder on the Mac.** The places float in a rounded panel, back and
  forward, the views and the search are round, folders are drawn as Finder draws
  them, and a chosen icon has its name in blue. Finder's sorting, tags and sharing
  are left out. New folder sits beside the search, and the breadcrumb has the bottom
  row with Cancel and Choose (Saurav, 2026-12-28).
- **What the window was opened for isn't drawn in it.** The question a page or an
  agent asks is the window's name for a screen reader (Saurav, 2026-12-28).
- **Files are shown but can't be chosen**, so a person sees where they are.
- A team server's folders are not offered: they aren't the person's.
- **The system's folder dialog is kept only for installing an app from a folder,** where
  the Mac app itself reads what was chosen. It can show only the Mac's own folders, so a
  project on another computer can't use it. Files are still picked with the system's
  dialog (Saurav, 2026-12-28: "this should be the default folder picker").

## States

One picker for each page, held by `bridgeStep`:

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Pressed: the person presses in the page
    Pressed --> Idle: 30 seconds pass, or a tab was asked for
    Pressed --> Open: the page asks
    Open --> Idle: chosen, or closed (null)
    Open --> [*]: the page goes, the picker closes unanswered
```

A new folder in the folder window:

```mermaid
stateDiagram-v2
    [*] --> Naming: New folder
    Naming --> [*]: Escape, nothing is made
    Naming --> Making: Enter, or a press elsewhere
    Making --> Naming: refused, the name stays
    Making --> [*]: made, and chosen
```

## Requirements

- **APPPICK-001**: A page that was pressed asks once and is told the folder or the model the person chose, or null when they closed the picker without choosing. A thinking level counts as a choice of its model, as in the composer. A model comes with its name and the agent that runs it. A page may ask for a folder on the computer it runs on only.
  Required scenarios: told-the-choice, closed-is-null, level-counts, chooses-in-the-window, only-here
- **APPPICK-002**: A page that wasn't pressed, that asks while its picker is open, or that asks for something else is refused with the reason, and nothing opens.
  Required scenarios: needs-a-press, one-at-a-time, unknown-ask
- **APPPICK-003**: When the page goes, its picker closes, and nobody is told what was chosen after that.
  Required scenarios: page-left
- **APPPICK-007**: A page may ask for an account at Boat, Modal or Lambda. Nessa answers with the service when it is connected already. Otherwise it opens its own dialog to sign in or take a key, and answers once that is done, or null when the person closes it. A locked vault is unlocked first. An account that can't be read says why in the dialog and can be asked again. Closing the dialog during a browser sign-in cancels that sign-in. The page is never told a key.
  Required scenarios: connected-already, connects-here, closed-is-null, locked-first, cannot-be-read, unknown-service
- **APPPICK-010** [test]: A page of a plugin that may read text messages may ask for access to them. The Mac app answers at once when macOS allows it already. Otherwise it opens the guide and answers when macOS allows it, or null once the guide is gone without that. Without that right, off the Mac app, or where there is nothing to let in, it is refused `unavailable`, and the page says how to do it by hand.
  Required scenarios: allowed-already, told-when-allowed, closed-is-null, cannot-ask, not-its-right
- **APPPICK-004**: The folder window starts at the folder it was given, else at home. It chooses the folder pressed last, and never a file. During a search it chooses only a folder that was found.
  Required scenarios: starts-at-home, never-a-file, by-keyboard, only-what-is-found
- **APPPICK-005**: A new folder appears where its name belongs, is made once it is named, and is then the chosen one. Escape makes nothing. A refused name stays to be changed, with the reason beside it. One whose answer was lost is asked for again as the same request, so it is made once.
  Required scenarios: named-in-place, escape-makes-nothing, refused-name-stays, lost-answer
- **APPPICK-006**: A folder or a computer that doesn't answer says why and can be asked again. It can't be chosen, and neither can anything on a computer that left while the window was open.
  Required scenarios: closed-folder, asks-again, computer-left
- **APPPICK-008**: Pressing the end of the breadcrumb, or `/` or `~` in the list, lets a person type a path. `~` is the home folder of the computer shown. Enter goes there. Choose goes there and chooses it. A refused path stays to be changed: the field's outline turns red until the next key, and the reason is its tooltip and is said to a screen reader (Saurav, 2026-12-28: "users will know"). One that is left with Escape, or by going elsewhere, changes nothing, even when the computer answers later.
  Required scenarios: reads-a-path, goes-to-a-path, starts-with-a-key, refused-path-stays, left-alone, laid-out, laid-out-webkit
- **APPPICK-009**: Nessa's own questions for a folder use this window: where a new project's agents work, and which folder a project is linked to. It shows the computer the project is on, over SSH or in the cloud too, and no other. A project on a team server is asked for no folder.
  Required scenarios: new-project, its-computer

## Who owns what

| Fact | Owner |
|---|---|
| Whether this press was used, and which picker is open for a page | `bridgeStep` in `installed-apps/model/frame-bridge.ts` |
| What an ask may hold | `installed-apps/model/app-pick.ts` |
| Where the folder window is, and back and forward | `folder-picker/model/folder-view.ts` |
| What a typed path means | `typedPath` in `folder-picker/model/folder-view.ts`; whether it is there, the gateway of that computer |
| What is in a folder | The gateway of that computer, through `folder-picker/adapters/gateway/machine-folders.ts` |
| Which computers there are, and the one a project is on | `folder-picker/model/picker-machines.ts`, from the window's gateways |
| Whether a folder may be used | The gateway that computer runs, when the project is made or the folder is linked |

## Verification of APPPICK-007

- `src/desktop/settings/ui/connect-account.test.tsx`, `src/desktop/installed-apps/model/app-pick.test.ts`.
- `verification/eval/desktop/stories/app-picks-account.ts`: a page connects Lambda with a stand-in provider.

## Not here

- An agent's question that shows the folder window in a chat comes next on the same issue.
- Choosing a file, and choosing several folders.
