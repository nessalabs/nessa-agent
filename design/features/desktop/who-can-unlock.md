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

- **After a new recovery code:** a row says that Nessa Cloud still uses the old one,
  in Accounts and under Settings › Security. "Switch…" takes the old code. Someone who
  lost it can switch without it, after reading that their other devices will ask.
- **When the key was replaced without the code:** "Did you replace your key?" comes up
  by itself, once for each new key. "Yes, it was me" goes on with it. "No, take it
  back" asks for the recovery code. Neither button is the suggested one. Closing it
  decides nothing: the row says that nothing is synced here, and asks again.

## A replaced key and a new code

A thief with one of the person's devices can replace the key, but not with the
recovery code. So a device that sees a step without the code
[stops and asks](../../../docs/state/services/gateway/account-key-takeover.md).

```mermaid
stateDiagram-v2
    [*] --> Asks: the key was replaced
    Asks --> Asks: replaced once more, so the earlier yes is dropped
    Asks --> GoingOn: yes, it was me
    Asks --> Code: no, take it back
    Code --> Asks: back
    Code --> Code: wrong code
    Code --> Open: the code took it back
    GoingOn --> Open: this computer is in the new key
    GoingOn --> OpenHere: it is not
    GoingOn --> GoingOn: lost answer, try again
    Asks --> [*]: closed, nothing decided
    OpenHere --> Open: approved, or the recovery code
    Open --> [*]
```

```mermaid
stateDiagram-v2
    [*] --> OldCode: a new code waits
    OldCode --> OldCode: wrong code, or a lost answer sent again
    OldCode --> InPlace: the old code fits
    OldCode --> Lost: I lost it
    Lost --> OldCode: back
    Lost --> InPlace: switch without it
    InPlace --> [*]
```

Taking the key back leaves only this computer in. The others are let in again with
the number, because nobody can tell which of them a thief holds.

## Devices on your account

"Devices on your account" is [the one list](../gateway/nessa-cloud-devices.md) of what
is signed in to the account or can open the person's things, this computer first. Every
other one can be removed. One that can open things needs the recovery code, because
the key is replaced. One that can't is only signed out, so it asks for no code. This
computer can't be removed here: it would lock itself out.

```mermaid
stateDiagram-v2
    [*] --> List
    List --> Remove: Remove…
    Remove --> List: back
    Remove --> Remove: wrong code, a lost answer sent again, or the key is gone and it is still signed in
    Remove --> List: a later read no longer names it
    List --> [*]: Done
    Remove --> [*]: closed
    List --> [*]: this computer lost the key
```

A computer that got in with only the recovery code, and was never compared with this
one, is [left out too](../gateway/account-key.md). The question says so before anything
is sent.

A yes whose answer was lost may still let that computer in, so the gateway refuses
"Not me" after it. The approval then says to remove the computer from this list, and
the gateway lists it from the moment the yes was sent.

Two computers with the same name also show the end of their ids. The key's state says
nothing about which computers have it, so an open list is read again by itself every
30 seconds, when the window comes back, and after each change.

## Making the key

A person has no account key until something needs one: syncing, or a private page.
Any screen can put `AccountKeyStep` in front of that. It asks nothing when there is
nothing to ask, and ends once with **ready**, **cancelled** or **failed**. Only
**ready** means that this computer holds the key, so only then does the screen go on.

```mermaid
stateDiagram-v2
    [*] --> Unlocking
    Unlocking --> Looking: the vault is open
    Unlocking --> Cancelled: the vault stays locked
    Looking --> Ready: the key is here
    Looking --> OpenHere: another computer has it
    Looking --> Checking: somebody replaced it
    Checking --> Ready: it was them, or the code took it back
    Checking --> OpenHere: the new key is not here
    Checking --> Cancelled: closed
    Looking --> Telling: nobody has one
    Telling --> Making: the person understands that only they can open things
    Telling --> Cancelled: closed
    Making --> Ready: made
    Making --> Code: no recovery code yet
    Code --> Making: the code was typed back
    Code --> Cancelled: closed
    Making --> OpenHere: another computer was first
    OpenHere --> Ready: approved, the recovery code, or started over
    OpenHere --> Cancelled: closed
    Looking --> Problem: no answer
    Making --> Problem: refused, or the answer was lost
    Problem --> Making: try again
    Problem --> Looking: read again
    Problem --> Failed: closed
    Ready --> [*]
    Cancelled --> [*]
    Failed --> [*]
```

Before the first key is made, one short question says that only the person can open
these things, and that nobody, Nessa included, gets them back without a device or the
recovery code.

Where Nessa offers to help, the same question has two answers: **Only me**, which is
picked, and **Me and Nessa**. The second says that Nessa can open things too. The
answer goes along with making the key, so there is never a key without its choice.
[What the help is](../gateway/account-key.md#letting-nessa-help) and who else it lets
in belongs to the gateway's page.

```mermaid
stateDiagram-v2
    [*] --> OnlyMe
    OnlyMe --> MeAndNessa: chosen before the first key, or Allow in Settings
    MeAndNessa --> OnlyMe: Only me in Settings, starting over, or removing a device
    MeAndNessa --> MeAndNessa: a new computer opens things with one press
```

Where Nessa offers its help, the row in Settings is called "Who can open my things",
in the words of that question.

A new computer then offers **Open with Nessa** first. The list of devices says which
ones Nessa let in, and when. In Settings the choice **Me and Nessa** switches this
help wherever Nessa offers it.

Someone with no device and no code left presses **I lost it** where the code is asked
for. The next screen says what [starting over](../gateway/account-key.md) deletes. Only
its own button starts it.

The gateway says whether a recovery code is missing. The step never judges that
itself, and asks for one code at most. Waiting for the vault counts as making, so
nothing says it failed before it was tried.

Settings can show another gateway's account, while the vault dialogs always open this
window's own vault. `CloudSources.vaultHere` says whether both are the same computer.
If not, the step says to make the code on that computer.

## Who owns what

| Fact | Owner |
| --- | --- |
| Whether this computer can open things, who asked, who may unlock | `AccountKeySource` |
| Whether a change arrived, and its one id when it is sent again | `useHeld` in `src/desktop/cloud` |
| Whether a key or a recovery code has to be made first | the gateway's answer to `accountKey.create` |
| Whether the account's gateway is this window's own | `vaultHere`, set where the sources are wired |
| Making the code | the vault's `VaultRecoveryCodeDialog` |
| Whether the key was replaced, by which one, and whether a new code waits | the gateway's `accountKey.getStatus` |
| Whether the question about a replaced key comes up by itself | `askingReplacedReducer` in `src/desktop/account-key/model/replaced.ts` |
| Which dialog a change in flight belongs to | that dialog: each has its own `useAccountKey`, and reads only the kinds of change it sends |
| What the step does next | `src/desktop/account-key/model/making.ts` |
| What is signed in | Nessa Cloud's one list, read with `accountKey.listDevices` |
| Which devices have the key, and whether one may be removed | the gateway's `accountKey.listDevices` and `accountKey.removeDevice` |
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
- **ACCOUNTKEY-005** [property]: Approve and Not me go to the request whose name and number are on the screen. A request that arrives later never takes its place, not even while an answer is still open, and one that ended closes the dialog. The answers rest for half a second when they appear, so a click meant for something else approves nobody. Screen readers reach the question also when an artifact or another dialog was already open.
  Required scenarios: approve, turn-away, later-request-waits, ended-request-closes, put-off, lost-approval, no-longer-asking, locked-vault, unread-approval, signed-out, signed-in-again, ended-after-refusal, another-gateway, own-gateway, workspace-switched, above-an-open-screen, above-an-artifact-in-the-window, above-an-artifact-in-the-window-webkit
- **ACCOUNTKEY-006**: The recovery code opens things on a new computer. A wrong one can be corrected, and closing forgets it.
  Required scenarios: code-opens, wrong-code, wrong-code-after-lost-answer
- **ACCOUNTKEY-007**: The screens show in the app's window from the built-in sample account.
  Required scenarios: approve-in-the-window
- **ACCOUNTKEY-008**: Every state, change and refusal of the gateway's `accountKey.*` has one meaning here. While keys are being replaced the servers count as able to unlock things. A failure that may have happened is never shown as refused, and a recovery code the gateway can't read is a wrong code.
  Required scenarios: every-state, every-page, every-change, every-refusal
- **ACCOUNTKEY-009**: The screens hear of a computer that asks, an approval and a sign-out without anyone pressing anything, and hear nothing when nothing changed. A window that is hidden or shows none of this asks nothing. An older answer never counts over a newer one. While a computer asks, also before its number is known, the window looks every 3 seconds instead of every 30.
  Required scenarios: a-computer-asks, number-pending, asking-looks-often, signed-out, hidden-window, page-shown, late-read, keys-changed, failing-reads
- **ACCOUNTKEY-010**: In the app's window with a real gateway, the recovery code opens things here, and Nessa's servers can be let in and locked out.
  Required scenarios: through-the-gateway
- **ACCOUNTKEY-011** [property]: The step makes at most one key on its own, and ends as ready only when this computer holds the key. A lost answer is sent again under the same id. It always has a way on or a reason, and ends once.
  Required scenarios: every-order, is-caught, has-a-code, already-here, vault-stays-locked, locked-half-way, vault-opened, key-elsewhere, opening-closed, lost-answer, never-arrived, refused, slow-answer, reading-again, one-press, focus-returns, replaced, replaced-meanwhile
- **ACCOUNTKEY-012**: Someone without a recovery code keeps one first. Closing it makes no key, it is asked for once, and a failed read never takes it away. A code is made only when the account is on the computer whose vault this window opens.
  Required scenarios: no-code, code-cancelled, one-code, another-computer, failed-read
- **ACCOUNTKEY-013**: Turning on "Sync my artifacts" goes through the step, and syncs nothing unless it ended as ready.
  Required scenarios: sync-turned-on, no-key-no-sync, vault-stays-locked, sync-in-the-window
- **ACCOUNTKEY-014** [property]: A yes goes only to the replaced key that was on the screen when it was pressed, and never to a later one. The question ends only when the key is no longer replaced, comes up once by itself for each key, and never twice at a time. A computer the new key leaves out is led on to opening things here.
  Required scenarios: every-order, is-caught, asks-once, it-was-me, put-off, take-it-back, replaced-again, left-out, lost-yes, lost-approval, lost-take-back, one-at-a-time, replaced-in-the-window
- **ACCOUNTKEY-015** [property]: Until a new recovery code is in place, the screen says that the old one still counts. Switching without the old code is sent only from the screen that says that the other devices will ask.
  Required scenarios: every-order, is-caught, with-the-old-one, lost-the-old-one, after-a-new-code, locked-half-way, through-the-gateway
- **ACCOUNTKEY-016** [property]: Removing goes to the computer named on the screen, only with the recovery code, and counts as done only when a later read no longer names it.
  Required scenarios: every-order, is-caught, every-computer, same-name, with-the-code, another-computer, lost-removal, failed-read, removed-elsewhere, failed-yes, removed-in-the-window, removed-in-webkit, through-the-gateway
- **ACCOUNTKEY-017**: Listening for a computer that asks is part of the window itself. When parts of the window can't load, no failure is shown in a window in which nobody opened anything.
  Required scenarios: parts-that-do-not-load
- **ACCOUNTKEY-018**: The list says of each device what it is, whether it signed out, and whether it can open synced artifacts. One that can't open them is removed by signing it out, with no code. One that lost the key and is still signed in stays on the screen, which says so, until it is signed out too. A computer without the key shows the list too, and can sign the others out. The press that opens the question never answers it.
  Required scenarios: without-the-key, still-signed-in, this-computer-without-the-key, a-second-press-is-not-the-answer, through-the-gateway
- **ACCOUNTKEY-019**: Nobody gets a first account key without having read that only they can open their things, and that even Nessa can't get them back. Closing that question makes no key. It does not come up when the account has a key.
  Required scenarios: before-the-first-key, not-now, key-there-already
- **ACCOUNTKEY-020**: Starting over is sent only from the screen that says what it deletes, never by the press that opened it. A person without a recovery code keeps one first; what goes on after that is the same yes, for the key they saw, and a key made meanwhile asks for a new one. A lost answer goes on under the same id.
  Required scenarios: start-over, without-a-code, a-key-made-while-saving-the-code, lost-answer, through-the-gateway
- **ACCOUNTKEY-021**: Only the person can open things until they choose that Nessa can too. The question starts on "Only me", and the other answer says that Nessa can open them. Settings asks before it lets Nessa in, and saying "Only me" there needs no question. Only a computer whose person chose the help offers to open things with it. The list says which devices Nessa let in, and when.
  Required scenarios: only-me-unless-chosen, chosen, settings, opens-here, not-chosen, each-opening, through-the-gateway

## Alternatives

- A switch instead of two named choices. A switch hides what "off" means, and this
  is the choice people should understand most.
- Approving from the row without a dialog. The number has to be compared, so it needs
  a place of its own.

- A step that asks the vault whether it has a recovery code. The gateway already
  refuses without one, and a second judge could disagree with it.

## Plan

- [x] The model of what each standing says and offers.
- [x] The row, the question, opening a new computer and approving one.
- [x] A story in Chromium and coherence screens.
- [x] The step that makes the key, and the sync switch in front of it.
- [x] A replaced key, and a new recovery code with or without the old one.
- [x] The list of the person's computers, and removing one with the recovery code.
- [x] Private pages in the Share box go through the step.
- [x] The list is everything that is signed in, and one without the key is signed out.
- [ ] Turning syncing on against a real gateway, with its copies adapter.

## Verification

- `verification/eval/desktop/stories/account-key-sign-out-device.ts` signs a phone out
  against a real gateway.
- `src/desktop/account-key/model/screens.test.ts` goes through every standing with
  every state of a change, and every order of requests, reviews and closes.
- `src/desktop/account-key/ui/account-key-screens.test.tsx` presses through the
  screens with the in-memory account key of the Nessa Cloud contract.
- `src/desktop/account-key/model/making.test.ts` goes through every order of reads,
  answers, losses and presses of the step, with broken steps that it has to catch.
- `src/desktop/account-key/ui/account-key-step.test.tsx` presses through the step.
- `src/desktop/account-key/model/replaced.test.ts` goes through every order of
  answers, losses and presses for a replaced key and a new code, with broken screens
  that it has to catch.
- `src/desktop/account-key/model/computers.test.ts` goes through every order of reads,
  answers, losses, presses and removals elsewhere, with broken lists that it has to catch.
- `verification/eval/desktop/stories/account-key-new-code.ts` switches codes against a
  real gateway. It then puts back what the computer held before, so the gateway meets a
  key that was replaced without the code, and answers yes and no.
- `verification/eval/desktop/stories/account-key.ts` does it in Chromium, where the
  approval has to be drawn above Settings to be pressed.
