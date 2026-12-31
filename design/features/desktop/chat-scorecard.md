# Scorecard of a chat

## User intent

Saurav, 2026-12-30, on what happened in a chat: "This should just be like high level
overview", with the tool calls on "a dedicated screen". Later the same day: "i think we
should have scorecard like the decisions thing we have thats too much information for me to
see in the chat context", "i dont need to see that followed subtext when i have that icon
showing green", and "i dont think viewing the tool calls like this in the ui is scalable for
a realllly long chat". On steers: "easily able to query these steers so we can batch send
these to agents". Then: "just build the UI for it as components that another agent can use".

Somebody comes back to a chat and wants to know in a few seconds whether it needs them,
whether the work was tested, and where the time went. Chat details get one row, Scorecard,
with one short value. It opens a view with Overview, Tool calls, Rules and Steers. The
[prototype](https://claude.ai/artifact/TDsUdjbEK1PP1b3YjsCni8) shows it.
Issue: [#3379](https://github.com/nessalabs/nessa-agent/issues/3379).

## Scope

| In this step | Later, by whoever builds the backend |
|---|---|
| The components in `src/desktop/scorecard/ui` | Reading the facts from a chat's saved record |
| The data they take, `src/desktop/scorecard/model/scorecard.ts` | The gateway's calls, and who may ask |
| The interface they ask, `src/desktop/scorecard/application/ports.ts` | An adapter that implements it with those calls |
| Example data that implements it in memory | The row in chat details, and the view opened from it |

Nothing in the app shows these components yet, so nobody sees example data as if it were real.

## Observations and assumptions

- Agents report a tool call as pending, running, completed or failed, with its input. No exit
  code comes with it. Why a call failed is known only where the backend can tell, so a reason
  is optional.
- A rule is told to the agent with an ID and a revision. That it was followed is what the
  agent says about itself. The words on the icon say so.
- A chat can have more than a thousand calls. The window never holds all of them.
- A fact the backend can't tell is `null`, and its row is left out. It is never shown as zero.

## Decisions

- **One interface.** The view asks a `ScorecardSource` and draws the answer.
  Rejected: handing all data in as properties, which would put a whole long chat into the
  window and leave late answers to every user of the components.
- **The backend groups, counts and searches.** Calls with the same kind and the same command or
  file are one group. The window says how many it wants: 5 groups of each kind first, then 20 more at a time.
- **An answer stays with its question.** "Show more" asks about the list that is shown, never about
  a search that is still out. When a list has changed so much that its next part can't be found,
  the backend says `moved` and the window reads it again from the top.
- **A send has a request ID.** An answer can get lost after the chat has started. Sending the same
  steers with the same text again uses the same ID, so that it starts one chat.
- **"Passed later" is decided in the window** from the runs it shows. Runs come newest first, so
  every newer run is already there.
- **The overview is read again when the chat changes. A list is not**: it would move under the
  person's pointer. It is read when its tab opens, when the question changes, and on "Try again".
  Steers are read once and kept until the view closes, with what was picked.
- **The link to all rules opens the project's rules page that exists.** This adds no second one.

## States

Each tab has one question at a time, and each list one "Show more" at a time.

```mermaid
stateDiagram-v2
    [*] --> Looking
    Looking --> Shown: the answer to the newest question
    Looking --> CannotRead: refused
    CannotRead --> Looking: try again, or another question
    Shown --> Shown: another question is asked, the old answer stays until the new one
    Shown --> OutOfDate: the same question is refused when asked again
    OutOfDate --> Shown: try again
    Shown --> CannotRead: another question is refused
```

| Order | Result |
|---|---|
| Two searches are out and the older answers last | Its answer is dropped |
| "Show more" is out and the search changes | The rows of "more" are dropped |
| "Show more" is refused | The rows stay, and it can be pressed again |
| "Show more" is pressed twice | The second press does nothing |
| Another question is refused | The old rows go: they would stand under the wrong question |
| The same question is refused when asked again | The old rows stay, marked as out of date |
| Another filter is chosen, and a picked steer isn't among the first it shows | It is no longer picked, and is not sent |
| The same list is read again from the top, and a picked steer isn't loaded yet | It stays picked and counts. It goes once the whole list is there without it |
| Sending is refused | The text and the picked steers stay |
| The answer to a send is lost and the person tries again | The same request goes out again |
| The same steers and text go to the same agent from another list | The same request goes out again |
| Cancel, another pick or filter while a send is out | Nothing changes until its answer |
| The view is closed while a send is out or after its answer got lost, and the same is sent again | The same request goes out again, so it gives the chat of the first |
| Another tab is opened while a send is out, or after its answer got lost | The text, the picks and the request stay |
| "Moved" comes for a list that isn't shown any more | It is dropped |
| The next part of a list can't be found any more | The list is read again from the top |
| Another chat is opened | Nothing of the first chat stays |

## Requirements

- **CHATSCORE-001** [property]: However questions, answers and refusals fall together, what is shown answers the newest question that was answered, a refusal of another question never leaves rows of the old one, and asking again is always possible.
- **CHATSCORE-002** [property]: However "Show more", its answers, its refusals and new questions fall together, a list has each part once and in order, parts belong to the question shown, and one "Show more" is out at most.
- **CHATSCORE-003**: The row in chat details shows one short value for how the chat stands, for each way it can stand, and opens the scorecard.
  Required scenarios: each-standing
- **CHATSCORE-004**: The overview shows how the chat stands, tests, changes, rules, steers, tool calls, cost and time. It leaves out what isn't known. Tests that ran open the matching calls, and Changes, Rules, Steers and Tool calls open their own tab or view. What waits for the person has one button that goes to the chat.
  Required scenarios: finished, unknown-left-out, rows-open, waits-for-the-person
- **CHATSCORE-005**: Tool calls stand in groups by command or file, commands whose last run failed first, a few of each kind with the rest behind "Show more". They can be searched and filtered, a group opens to its runs, and a run leads to its place in the chat.
  Required scenarios: very-long-chat, search-and-filter, open-a-group, passed-later, show-in-chat
- **CHATSCORE-006**: Each rule is one line with an icon for followed, corrected or not come up, whose words are on hover and for a screen reader. A rule that came up opens to where it did.
  Required scenarios: each-rule-state
- **CHATSCORE-007**: Steers can be filtered by place, kind, days and whether they were sent, picked one by one or all that are shown, and sent to an agent with a text in one go. A refusal keeps the text and what was picked.
  Required scenarios: filter-pick-send, filtered-out-not-sent, list-read-again, send-refused
- **CHATSCORE-008**: Each tab says when it is looking, when it can't be read, and when it is empty, and can try again. Escape clears a search and leaves the sending form before it closes the view. While a send is out, it closes the view at once.
  Required scenarios: each-state, escape-in-steps
- **CHATSCORE-009** [property]: However sends, lost answers, refusals and cancels fall together, a view has one send out at most, its form can't be changed while it is out, and the same steers and text are always sent as the same request until the view has had its answer.
  Required scenarios: lost-answer, held-while-sending

## Who owns what

| Fact | Owner |
|---|---|
| Every number, group, rule use and steer | the backend, from the chat's saved record |
| Which answer is shown | `model/latest.ts` |
| Which parts of a list are shown | `model/parts.ts` |
| The words for each state | `model/words.ts` |
| Which picks stand when the list changes | `model/picks.ts` |
| Which steers are picked, and the text to send | `ui/use-steer-draft.ts`, until the view closes |
| Whether a send is out, and its request ID | `model/send.ts` |
| The requests without an answer, once the view is closed | `application/unanswered-sends.ts`, for each source and chat until the window closes |

## Plan

- [x] `state` The three pure models, explored in full.
- [x] `ui` The components, with example data and a Lightbox page.
- [ ] `backend` The source that reads a real chat.
- [ ] `wire` The row in chat details and the view opened from it.
- [ ] `story` An evaluation story, once a chat can show it.

## For whoever builds the backend

Implement `ScorecardSource`. Every answer is `{ ok: true, value }` or `{ ok: false, why }`.
`src/desktop/scorecard/adapters/in-memory/sample-scorecard.ts` is a small working one:
its grouping and searching show what the answers have to be.

| Call | Gives |
|---|---|
| `overview(sessionId)` | How the chat stands, and the numbers. `null` for what isn't known |
| `tools(sessionId, ask, limit)` | The sections in the order they are shown, each with its first `limit` groups |
| `moreTools(sessionId, ask, section, after)` | The next groups of a section |
| `runs(sessionId, groupKey, limit)`, `moreRuns` | The runs of a group, newest first |
| `rules(sessionId)` | The rules the chat was told, those corrected first |
| `steers(sessionId, ask, limit)`, `moreSteers` | The steers that match, newest first |
| `send(sessionId, send)` | Starts a chat with these steers and gives its ID |

Parts of a list:

- `more` is `null` when nothing is left. `left` counts items of the list, so groups and not runs.
- `cursor` is yours: the window only hands it back. The next part must go on where the last one
  ended, with nothing twice and nothing left out, also when a run arrives in between. Groups are
  sorted by their number of runs, which changes, so either keep the order you first answered with,
  or answer `moved`. The sample answers `moved` when the item isn't there any more.

Tool calls:

- A group is one kind and one target: the command as it was run, or the file, or the search words.
  From the kind an agent reports: `execute` is `command`; `edit`, `delete` and `move` are `edit`;
  `read` is `read`; `search` is `search`; everything else is `other`.
- `isFailing` is true for a command whose newest finished run failed. A run that is still going
  doesn't change it.
- With `everything`, failing commands stand in the section `failing` and not in `command`. With the
  filter `command` they stand in `command`. The filter `failed` gives the one section `failed`: each
  group that failed at least once, those failing first.
- `count` is the number of groups in `failing` and `failed`, and the number of runs in the others.
- `waiting` and `running` calls count in `toolCalls` and in a group's runs. A call the person refused
  is `not_run`, and never counts as a failure.
- `turn` is what the person reads, so the first turn is 1.

Rules, and what is missing for them:

- One row for each rule, with the newest revision the chat was told.
- **Nothing reports today that an agent followed a rule.** The gateway knows which rules it told a
  chat. Until agents report the rest, answer `told` for each rule and `null` for `rules` in the
  overview. Don't answer `not_used` for a rule the agent said nothing about.

The rest:

- Times on the person are the time a permission or a question stood open. The time the
  Decision Helper read a question first is not in it. `waitedOnYouMs` is part of `totalMs`.
- `days` is `null` for this chat: its steers have no limit in time.
- `send` with a `requestId` you have seen gives the chat it started the first time. It marks the
  steers as sent only when the chat has started. The same
  `requestId` can come while the first is still being worked on: it gives that same chat. If
  that send was refused, it is tried afresh. It is the same send even when `place` differs.
  A steer ID that is gone is left out of the chat; refuse only when none is left.

To put it into the app: provide the source at composition; put `ScorecardRow` above the Decisions
row in `workspace/ui/chrome/chat-context.tsx`; add a `scorecard` view to
`workspace/model/chat-details.ts`; and draw it with `ScorecardFocus` beside
`workspace/ui/chat-views/chat-decisions.tsx`. Then write the story above.

`ScorecardFocus` needs from its place: `source`, the same object on every draw; `at`, any text that
changes when the chat's record changes, which reads the overview again; `container`, the
element the other views beside the chat are given; and `agents`, those a chat can be started
with, without which nothing can be sent. `steersCommand` is optional: with it, the picked steers
can also be copied as a command. `ScorecardRow` takes the `standing` of the same
`overview` answer.
