---
id: desktop-chat-pull-checks-card
title: Watch a pull request's checks in its card
kind: statechart
status: implemented
summary: An agent names a pull request. The window reads its checks from GitHub
  through the gateway while the card is on screen, and stops once it is merged.
parent: desktop-chat
sources:
  - docs/state/tla/services/desktop/chat/PullChecksCard.tla
  - design/features/agents/chat-views.md
  - src/conversation/model/pull-checks.ts
  - src/conversation/application/pull-checks.ts
  - src/conversation/adapters/gateway/pull-checks.ts
  - src/conversation/ui/pull-checks-card.tsx
  - src/conversation/ui/use-on-screen.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/chat/PullChecksCard.tla
  config: tla/services/desktop/chat/PullChecksCard.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-31T05:25:55.642Z
  config: tla/services/desktop/chat/PullChecksCard.cfg
  modelDigest: fb2fa85c885602b016c05b972014cca2077d59d37f7a4209c3eb2f8834537f92
  states: 158
  held:
    - StartsOnlyWhileSeen
    - OneReadAtATime
    - NeverGoesBack
    - ShownIsOfThisSignIn
    - NeverLeftWaiting
  broke: []
  unchecked: []
---
# Watch a pull request's checks in its card

A person asks an agent to tell them when their pull request is green. The agent
shows a card that names the pull request. The card says how many checks passed,
which one it waits for, and how it ended.

One chart follows one pull request on one gateway in one window. Every card of
it in that window shares it.

```mermaid
stateDiagram-v2
    [*] --> Unseen
    Unseen --> Due: a card of it comes on screen
    Due --> Reading: its time came
    Reading --> Due: read / shown
    Reading --> Due: lost or GitHub out of reach / what was shown stays
    Reading --> Due: no sign-in, vault locked, not found / what was shown goes, says why
    Reading --> Final: merged / shown
    Reading --> Final: this person may not read it / only its name
    Due --> Unseen: last card leaves the screen
    Final --> Unseen: last card leaves the screen
    Reading --> Reading: last card leaves or comes back / the same read goes on
    Due --> Due: another GitHub sign-in / what was shown goes
    Reading --> Reading: another GitHub sign-in / this answer will be dropped
```

## Who owns what

| Fact | Owner |
|---|---|
| Which pull request the card is about | The view, in the session journal. The agent gives `owner/name` and a number, and nothing else |
| Its title, its checks, and whether it is open | GitHub, read by the gateway with the person's sign-in (`github.getPull`, [GitHub reads](../../gateway/github-reads.md)) |
| How often GitHub may be asked | The gateway's [budget](../../gateway/github-read-budget.md). A window's reads share it with agents and the issues page |
| Who may read it | The gateway, through Cedar, as for every `github.getPull` |
| How old a read may get | `pullFreshMs` in `src/conversation/model/pull-checks.ts`, for this card and for the card over a chat's row |
| When this window reads again | One reader for each window, `src/conversation/application/pull-checks.ts` |
| Whether a card is on screen | The card, by what the browser says about it |

- The agent writes no count and no result, so a card cannot say that checks
  passed when they did not.
- The card is not what tells the agent. An agent that must act when the checks
  end still watches them by its own means.
- GitHub's live events reach only repositories the person chose for them, and
  bring no checks to a window. So the window asks.

## What starts and stops a read

- A card on screen, in a window that is shown, is seen. Off screen, or in a
  hidden window, no read starts.
- A read begins 15 seconds after the last one began while a check runs, and 60
  seconds after it otherwise. Coming back on screen does not shorten that. After
  sleep there is one read, not one for each that was missed.
- A read that got no answer, such as one that waited for a connection, is tried
  again 5 seconds after it was lost, then 10, 20 and 40, then every minute. The
  card stays as it was.
- A read goes on when the card leaves the screen, and a card that comes back
  waits for the same one. So one pull request never has two reads at a time.
- Checks that passed or failed are read again too, since a new commit or a second
  try starts them again. A closed pull request may open again. Only a merged one
  is final while it stays on screen.
- Another GitHub sign-in takes away what was shown and drops the answer that is
  on its way. The main window is told of a change made there. The panel is not told: it
  learns it from its next read, within a minute, and shows a merged pull request
  until its card comes on screen again.
- A card that the agent ended reads nothing. It says that it is no longer followed, not how
  the checks ended, since only the agent would say so.

One read is about six requests to GitHub. Those whose answer did not change are
not counted by GitHub.

## What the card says

A check runs here from when it is queued until it ends.

The first row that fits holds.

| Facts | Card | Next read |
|---|---|---|
| Not read yet | The pull request's name, `name #12`, and "Reading its checks" | now |
| This person may not read it, or this gateway has no GitHub | Its name and "Open it on GitHub" | none |
| It cannot be read | A small card that says why: GitHub is not connected, the vault is locked, not found, or refused. Also that GitHub cannot be reached, but only if nothing was read before | 60 s |
| Merged | Small, "Merged" | none |
| Closed | Small, "Closed" | 60 s |
| Every check told, and there is none | Small, "No checks yet" | 60 s |
| A check runs, every check told | A ring with how many passed, the title, "9 of 14 passed", "1 failed" if so, and "Waiting for" one that did not end | 15 s |
| A check runs, not every check told | The title and "Checks are running", no numbers | 15 s |
| Failed, every check told | Small and red, "2 of 14 checks failed" | 60 s |
| Failed, not every check told | Small and red, "Some checks failed" | 60 s |
| Passed, every check told | Small with a green tick, "All 14 checks passed" | 60 s |
| Passed, not every check told | Small with a green tick, "All checks passed" | 60 s |
| Not every check told, and none of those runs or failed | Small, "Not every check could be read" | 60 s |

Every card opens the pull request on GitHub when it is pressed.
