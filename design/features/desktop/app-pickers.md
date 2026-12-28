# An app asks the person for a folder or a model

## User intent

Saurav, 2026-12-26: "the model picker, we should make it what we have in our
composer, so we don't need to update several places", and agents and apps should
be able to show "a Finder-like" picker when they ask for a place: "show it as a
modal", with a new folder that appears in the list as in Finder, and the computer
chosen "at the bottom corner in a drop down".

Issue: [#2951](https://github.com/nessalabs/nessa-agent/issues/2951).

## The pieces

| Piece | What it does alone |
|---|---|
| [A computer's folders](../gateway/machine-folders.md) | One gateway lists, searches and makes folders for its owner |
| The folder window (`src/desktop/folder-picker/`) | Shows the folders of the computers this window is connected to, and answers with one |
| The composer's model picker (`src/desktop/ui/catalogue-model-picker.tsx`) | The one list of models, with stars and thinking levels |
| `pick`, on the page's `nessa` | A page asks for one of the two and is told what the person chose, or null |

A page draws neither. It never learns what else was in the list, only the choice.

## Decisions

- **A choice gives no access.** A path that comes back is words the person chose.
  Whoever uses it later is checked by its own owner, such as a new project or a
  [linked folder](../agents/linked-folders.md). So asking needs no permission of
  its own.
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
- **APPPICK-004**: The folder window starts at the folder it was given, else at home. It chooses the folder pressed last, and never a file. During a search it chooses only a folder that was found.
  Required scenarios: starts-at-home, never-a-file, by-keyboard, only-what-is-found
- **APPPICK-005**: A new folder appears where its name belongs, is made once it is named, and is then the chosen one. Escape makes nothing. A refused name stays to be changed, with the reason beside it. One whose answer was lost is asked for again as the same request, so it is made once.
  Required scenarios: named-in-place, escape-makes-nothing, refused-name-stays, lost-answer
- **APPPICK-006**: A folder or a computer that doesn't answer says why and can be asked again. It can't be chosen, and neither can anything on a computer that left while the window was open.
  Required scenarios: closed-folder, asks-again, computer-left
- **APPPICK-007**: Pressing the end of the breadcrumb, or `/` or `~` in the list, lets a person type a path. `~` is the home folder of the computer shown. Enter goes there. Choose goes there and chooses it. A refused path stays to be changed, with the reason. One that is left with Escape, or by going elsewhere, changes nothing, even when the computer answers later.
  Required scenarios: reads-a-path, goes-to-a-path, starts-with-a-key, refused-path-stays, left-alone, laid-out, laid-out-webkit

## Who owns what

| Fact | Owner |
|---|---|
| Whether this press was used, and which picker is open for a page | `bridgeStep` in `installed-apps/model/frame-bridge.ts` |
| What an ask may hold | `installed-apps/model/app-pick.ts` |
| Where the folder window is, and back and forward | `folder-picker/model/folder-view.ts` |
| What a typed path means | `typedPath` in `folder-picker/model/folder-view.ts`; whether it is there, the gateway of that computer |
| What is in a folder | The gateway of that computer, through `folder-picker/adapters/gateway/machine-folders.ts` |
| Which computers there are | `folder-picker/model/picker-machines.ts`, from the window's gateways |

## Not here

- An agent's question that shows the folder window in a chat comes next on the same issue.
- Choosing a file, and choosing several folders.
