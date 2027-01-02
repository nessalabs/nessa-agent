# Trying the installed Mac app

## User intent

Saurav asked on 2027-01-01: "are we not testing these things properly how can we
automate finding these issues i've told you about i dont want to be the
bottleneck here for testing and finding issues"
([issue 3492](https://github.com/nessalabs/nessa-agent/issues/3492)). The faults
of that day showed only in an installed `Nessa.app`: password prompts after an
update, a slow start and reconnect, a card that jumped to System Settings. The
window stories draw Nessa's pages in a browser, so none of them could see it.

`verification/eval/mac-app/walk.mjs` is a person's first day with a new build.
It installs the app on a Mac that GitHub throws away afterwards, sets it up,
installs the next build over it, ends its server and asks for access. It writes
down facts. `judge.mjs` turns the facts into one result for each check, named as
in the release check that Saurav and Claude keep.

```mermaid
flowchart LR
  B[built Nessa.app] --> W[walk]
  H[hands: windows, words, clicks] <--> W
  W -->|facts| J[judge]
  J --> R[works, broken or unknown]
```

To try something new, add a step that writes a fact, and a check that reads it.

## Requirements

- **MACWALK-001**: A check is unknown when its facts are missing, never working. One that fails on a fact it has is broken, even when another fact is missing. What could not be read, listed or watched is a missing fact, not a zero.
- **MACWALK-002**: The walk replaces the installed Nessa, its data and the default keychain, so it refuses every computer but a Mac that GitHub throws away, before it touches anything.
- **MACWALK-003**: The next build is the same app with other signatures and another runtime fingerprint, which is what a local build without a certificate looks like to macOS. A next build that kept a signature stops that step.
- **MACWALK-004**: After an update macOS asks at most once, and at any other start never. Questions are counted until Nessa is quit, and one that stays open hides the next, so the count is then unknown. Without a key of the vault in the keychain there is nothing to ask for, so the check is unknown.
- **MACWALK-005**: The card that is dragged into System Settings comes at the first press, beside its window, names Nessa, and stays with the window when it moves.
- **MACWALK-006**: After an update one app, one panel and one server run, and the Dock shows one Nessa.
- **MACWALK-007**: When the server ends, a new one runs, and a window that said so is connected again within five seconds.
- **MACWALK-008**: A step that fails is written down with a picture, and the steps after it still run. The program fails when any check is broken.
- **MACWALK-009**: Nessa is gone within fifteen seconds after it is told to quit. What still runs then is told with the result, since the panel and the server may stay on purpose.
- **MACWALK-010**: A panel that crashes is running again within fifteen seconds and the log says how it ended (PANELAPP-015). One that was told to end stays away.
- **MACWALK-011**: When a start of Nessa also starts the panel, the panel is not the app in front afterwards, so what a person types reaches the window of Nessa. A start that finds an older Nessa still running quits it first.

## Verification

- `node --test verification/eval/mac-app/*.test.mjs`, in `pnpm scripts:test`:
  MACWALK-001, MACWALK-002, and how MACWALK-004 to MACWALK-007 and MACWALK-009
  to MACWALK-011 are judged.
- `.github/workflows/mac-app.yml`: all of it on a real Mac, for the newest `main`
  four times a day, and for any branch when it is started by hand.

## Limits

- The limits on time are loose. A rented Mac is several times slower than a
  person's, so they catch a start that got much slower, not one that got a
  little slower.
- Touch ID, Nessa Cloud's documents and a build signed with an Apple certificate
  need a person's own Mac. Their prompts are not counted here.
- No coding agent is signed in there, so no chat is answered.
- The screen is 1024 by 768 points, with one display.
