# Feature: Agents and skills in Settings

## User intent

From the project chat (2026-12-31): "build importing agents from your desktop and then that screen for agents and skill". A person sees all saved agents and skills in one place, adds the ones they already have for other coding tools on this computer, writes and changes them, gives skills to an agent, and compares versions.

Creating one asks only for a name and a look. No page says what is obvious. An agent is a drawn character, a skill a colored tile (Saurav, 2026-12-31). Issue #3436.

Not here: talking to a saved agent in a chat, and a chat that writes one.

## Owners

| Fact | Owner |
| --- | --- |
| What is saved, its versions, looks and numbers; what lies on the computer and what becomes of it | The gateway ([definitions](../gateway/definitions.md)) |
| Who may read, change or add | The gateway's Cedar policy |
| The list as last read | `ui/definitions-tab.tsx` |
| A change that was sent: its gateway and request id | `adapters/definitions-gateway.ts`, one for each gateway, made once by `dependencies.ts` and never the one that follows the active workspace |
| Which environment is shown | [Settings for all environments or one](settings-environments.md), reach "one" |
| Which models an agent can run | The gateway's agent list, through `ui/use-models.ts` |
| The open place, the draft, and the change under way | `settings/definitions/application/desk.ts`, one desk for each gateway, kept until Nessa is closed |
| Order, search, groups, folding, changed lines, which skills go with an agent | `settings/definitions/model/`, plain functions |

## Rules

- **DEFSPAGE-001**: Every page of the list is read before it is shown. A list that can't be read, or read again, says so and offers to try again.
- **DEFSPAGE-002**: Search looks in names and descriptions. What is put away is shown only when asked for. More than twelve of a kind, shown whole, are rows instead of cards.
- **DEFSPAGE-003**: A new one needs a name and a look. A typed name becomes one the gateway takes, and one already used is not offered. Nothing is saved until its text is, and then its look is saved too; if only the look fails, that is said. A name someone else took meanwhile gets a number, and the text stays.
- **DEFSPAGE-004**: The same name gives the same look everywhere until a look is chosen.
- **DEFSPAGE-005**: A long file is read part by part and shown whole when asked. Its headings are listed, without the ones that stand in code.
- **DEFSPAGE-006**: A save sends only what changed, against the version it began from, with the file's own line endings. "Save" keeps the version in use as it was, "Save and use" changes it, and when only the second half fails, the saved version is offered for use. A version someone else saved meanwhile is not replaced before the person is told. Cancelling with changes asks first. Leaving the page keeps the draft until Nessa is closed, for its own gateway only, and a save under way goes on. A skill or agent put away meanwhile can be brought back without losing the draft.
- **DEFSPAGE-007**: What is on the computer and can be added is offered once, skills and agents each on their own page with their own "Add all", which adds what a search leaves. Long descriptions take two lines and push nothing aside. An agent brings the skills it names, and skills are added before agents. One that fails says why and the others go on. What can't be added is listed with its reason, and a folder not read in full is named.
- **DEFSPAGE-008**: Giving an agent a skill, taking it away, or choosing its model makes a version that is in use at once. A skill that is put away or gone can still be taken from an agent.
- **DEFSPAGE-009**: Two versions are called better or worse only when the difference is unlikely to be luck. The changed lines, and the files that came, went or changed, are exactly those that differ, and no more lines than needed. Above 2,000 changed lines, everything between the first and the last change is shown.
- **DEFSPAGE-010**: The same ask sent again after no answer carries the same request id, so it is done once, also when something else about the same one was changed in between or the active workspace was switched. A refusal is told in the words for its own code.
- **DEFSPAGE-011**: Against a real gateway, in Chromium and in WebKit, a person adds everything found on the computer, changes a skill and puts it in use, writes a new agent and gives it that skill. The gateway then holds exactly that. Nothing reaches past the page's edge at a wide and at a narrow width. When the text is short and the window narrow, its details follow right under it.
  Required scenarios: found-changed-and-written, the-same-in-webkit
- **DEFSPAGE-012**: Found ones are in a group for each publisher they were installed from, in the order of the alphabet, each with its count and its own "Add all". What has no recorded origin comes last. Nothing is guessed from a name, and when no origin is recorded there are no groups.
- **DEFSPAGE-013**: The title, "Add all" and the search of a page of found ones stay at the top while the list scrolls, and nothing shows through them. Typing in the search goes back to the first match, and a button reached with the keyboard is never behind them. Checked in the story of DEFSPAGE-011.

## Waiting and failing

| When | What a person sees | What is kept |
| --- | --- | --- |
| The list is being read | Nothing moves; the page is empty until it is there | The list read before, on a second visit |
| The list can't be read | A sentence and "Try again" | Nothing is changed |
| A change is under way | Its buttons can't be pressed and its text can't be changed | The draft |
| A change is refused | A notice with the reason | The draft, still open |
| No answer to a change | A notice; pressing again first sends the same request, so a save that did land is not made twice or taken for someone else's. A new one that landed keeps its name when someone else changed it since; its page then says which version came between | The draft |
| Someone else saved first | A notice that it has changed since; the next Save names their version before it is replaced | The draft, and their version |
| Adding stops halfway | What was added is there; each failure stands on its row | Everything added before |
| The page is left while adding | The one under way ends, the rest is not added | What was added |

Reading the list is O(saved) and one screen of it is O(shown). Finding changed lines is O((lines of both) × (changed lines)), at most 2,000 steps.

## Verification

- `src/desktop/settings/definitions/adapters/definitions-gateway.test.ts`: DEFSPAGE-001, 005, 007 and 010.
- `src/desktop/settings/definitions/model/*.test.ts`: DEFSPAGE-002 to 009 and 012.
- `src/desktop/settings/definitions/ui/definitions-tab.test.tsx`: DEFSPAGE-001, 003, 006, 007, 008, 010 and 012 on the drawn page.
- `src/desktop/dependencies.test.ts`: DEFSPAGE-010 after a switch of the active workspace.
- `verification/eval/desktop/stories/agents-and-skills.ts` and `agents-and-skills-webkit.ts`: DEFSPAGE-011 and 013.
