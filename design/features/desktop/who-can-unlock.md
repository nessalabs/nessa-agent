# Who can unlock my things

## User intent

A person decides once whether Nessa's servers can unlock what they keep in Nessa
Cloud. A new computer opens those things after a computer they already use says yes,
or with the recovery code. Nothing gives access without a clear yes.

Builds on the [Nessa Cloud contract](cloud-contract.md), whose `AccountKeySource` is
the only way to read or change the account key, and on the
[vault screens](vault-screens.md) for the recovery code field.

## What the person sees

- **Settings › Accounts**, under "Sync my artifacts": "Who can unlock my things",
  with **Only me** and **Me and Nessa**, and one sentence for the one in use.
- Picking the servers opens a question with one Allow button. Going back to Only me
  asks nothing. Until the servers are locked out, the row says that they can still
  unlock things.
- **On a new computer:** the row says that synced artifacts are locked here. "Open
  them…" asks the person's other devices, or takes the recovery code.
- **On a computer they already use:** "Approve MacBook Air?" with the number the new
  one shows. Not me turns it away. Closing it decides nothing, and the row keeps
  offering it.

## The flow

```mermaid
stateDiagram-v2
    [*] --> Locked
    Locked --> Asking: ask my other devices
    Asking --> Comparing: a device answers with a number
    Comparing --> Waiting: same number
    Comparing --> Locked: different number
    Asking --> Locked: stop, or no answer in ten minutes
    Waiting --> Open: approved on the other device
    Waiting --> Locked: turned away or too late
    Locked --> Open: recovery code
    Asking --> Open: recovery code
    Open --> [*]
```

## Who owns what

| Fact | Owner |
| --- | --- |
| Whether this computer can open things, who asked, who may unlock | `AccountKeySource` |
| Whether a change arrived, and its one id when it is sent again | `useHeld` in `src/desktop/cloud` |
| What each standing says and offers | `src/desktop/account-key/model/` |
| Which request a dialog is about | the open dialog, fixed until it closes |

Settings can show another gateway's account. The row reads, changes and approves
through that gateway; only a request to this window's own gateway appears by itself,
whichever workspace is selected.

The gateway pushes nothing about the key, so
`src/desktop/cloud/adapters/gateway/account-key.ts` looks while the window can be
seen, and at once when it comes back:

| What it heard last | Looks again after |
| --- | --- |
| A computer asks, or this one waits | 3 seconds |
| Keys are being replaced | 3 seconds, doubled up to 30 |
| Anything else | 30 seconds |
| The read failed | the time above, doubled with each failure up to 5 minutes |

It tells its followers only when the answer is another one than before, so a
refused change keeps its message until then.

A computer without the key can't read the names of the ones that have it. The
dialog then says "one of your other devices".

A refused answer to a change that is sent again is taken as
final only for a wrong code and an ended request; anything else may still have
happened the first time.

## Requirements

- **ACCOUNTKEY-001**: Nessa's servers get access only when the person presses Allow in the question that says what it means. Picking the choice, closing the question or a failed read sends nothing.
  Required scenarios: allow-asks-first, closing-allows-nothing, failed-read-sends-nothing
- **ACCOUNTKEY-002** [property]: The row never says that only the person can unlock things while the servers may still be able to.
  Required scenarios: every-standing, still-locking-out
- **ACCOUNTKEY-003**: A change whose answer was lost says so and is sent again under the same id.
  Required scenarios: lost-answer, sign-in-renewed
- **ACCOUNTKEY-004**: A new computer opens things only after the person said that both numbers match and the other device approved. A different number stops asking.
  Required scenarios: ask-and-compare, different-number, nobody-answered, names-unknown
- **ACCOUNTKEY-005** [property]: Approve and Not me go to the request whose name and number are on the screen. A request that arrives later never takes its place, not even while an answer is still open, and one that ended closes the dialog. The answers rest for half a second when they appear, so a click meant for something else approves nobody.
  Required scenarios: approve, turn-away, later-request-waits, ended-request-closes, put-off, lost-approval, no-longer-asking, locked-vault, unread-approval, signed-out, signed-in-again, ended-after-refusal, another-gateway, own-gateway, workspace-switched
- **ACCOUNTKEY-006**: The recovery code opens things on a new computer. A wrong one can be corrected, and closing forgets it.
  Required scenarios: code-opens, wrong-code, wrong-code-after-lost-answer
- **ACCOUNTKEY-007**: The screens show in the app's window from the built-in sample account.
  Required scenarios: approve-in-the-window
- **ACCOUNTKEY-008**: Every state, change and refusal of the gateway's `accountKey.*` has one meaning here. While keys are being replaced the servers count as able to unlock things. A failure that may have happened is never shown as refused, and a recovery code the gateway can't read is a wrong code.
  Required scenarios: every-state, every-page, every-change, every-refusal
- **ACCOUNTKEY-009**: The screens hear of a computer that asks, an approval and a sign-out without anyone pressing anything, and hear nothing when nothing changed. A window that is hidden or shows none of this asks nothing. An older answer never counts over a newer one.
  Required scenarios: a-computer-asks, asking-looks-often, signed-out, hidden-window, page-shown, late-read, keys-changed, failing-reads
- **ACCOUNTKEY-010**: In the app's window with a real gateway, the recovery code opens things here, and Nessa's servers can be let in and locked out.
  Required scenarios: through-the-gateway

## Alternatives

- A switch instead of two named choices. A switch hides what "off" means, and this
  is the choice people should understand most.
- Approving from the row without a dialog. The number has to be compared, so it needs
  a place of its own.

## Plan

- [x] The model of what each standing says and offers.
- [x] The row, the question, opening a new computer and approving one.
- [x] A story in Chromium and coherence screens.

## Verification

- `src/desktop/account-key/model/screens.test.ts` goes through every standing with
  every state of a change, and every order of requests, reviews and closes.
- `src/desktop/account-key/ui/account-key-screens.test.tsx` presses through the
  screens with the in-memory account key of the Nessa Cloud contract.
- `verification/eval/desktop/stories/account-key.ts` does it in Chromium, where the
  approval has to be drawn above Settings to be pressed.
