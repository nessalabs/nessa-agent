# Simulators: an iPhone on this Mac that people, chats and plugins can use

## User intent

Saurav, 2026-12-25: "a plan to add simulators to nessa as well sim-serve is the
one i thin which provides this streaming capability i only have ios so we can
have ios to start with"
([#2978](https://github.com/nessalabs/nessa-agent/issues/2978)).

Saurav, 2026-12-27: "lets support this as a native thing but still yk we can do
the work so any plugin can get the same level of access as well".

So Nessa owns the calls, and its own screen uses only calls a plugin can be
given. Saurav, 2026-12-30: "i see the phone didn't take that a lot", "we see a touch
sensation nicely with that hand and see where we clicked ... also its superfast". So a
finger is followed while it moves, and touch that Apple switched off is named and repaired.
Saurav, 2027-01-01: "i shoulnd thave to click on fix touch to fix tuch". So Nessa has a
hand of its own that Apple's switch doesn't reach.
This document is the calls. The picture goes over a
[live feed](live-feeds.md). What a Mac lacks, and how Nessa
installs it, is in [getting a Mac ready](simulator-setup.md).

## The pieces

| Piece | What it is |
| --- | --- |
| Simulator | A phone or tablet Apple's Simulator knows, by its id, on or off |
| Element | One thing on its screen: a name to point at it, its role, words and place |
| Input | A tap, a drag, a finger that is followed, text or a button |
| Helper | Nessa's own small Node program for one simulator that is on. It reads the screen and does the input |

Places on the screen are ten-thousandths of its width and height, whole numbers
from 0 to 10000, in the way it is turned now. Elements, taps and drags use the same ones, so no caller
has to know a phone's size.

## Decisions

- **Apple's Simulator keeps the record.** Which simulators there are and which
  are on is asked of `xcrun simctl` each time. Nessa keeps no list and no state
  of its own that could disagree with it.
- **serve-sim does the work on the phone.** It is open source (Apache-2.0),
  reads the screen, does input and streams the picture. Nessa runs version
  0.1.50 inside its helper as a library, not as its command.
- **The helper has no port.** serve-sim's own command opens one that every
  program on the Mac can use. Nessa's helper listens only on a socket in a
  folder that no other person of this computer can open, and asks for a secret
  that was made for this run.
- **One helper for one simulator, and it ends with Nessa.** It is Nessa's child
  and ends when its input closes, so it also ends when Nessa crashes. A helper
  someone started by hand is another program's and is left alone.
- **A helper is not something a caller sees.** The first call that needs one
  starts it. A simulator that was on before Nessa opened works the same as one
  Nessa turned on.
- **Turning off is the only thing that turns off.** Closing Nessa leaves a
  simulator on.
- **One thing at a time on one simulator.** Its calls wait for each other in the
  order they came. A stop does not wait for a start: it ends it, and refuses
  what came before it and still waits.
- **The picture says when it takes taps.** On a real Mac the iPhone took taps 5
  to 6 seconds after `simctl bootstatus` ended, about a second after its home screen
  came, and none of iOS's own notices came at that moment. So a start looks at the
  picture: a start screen is nearly all one color (98% there), a home screen is not (71%).
- **An element that is gone is refused, never guessed at.**
- **A touch at a place reads nothing first.** Reading the whole screen took 0.6 to 1.4
  seconds on a real Mac, so only a tap by name does it.
- **A finger is told in numbered steps.** Its first step puts it down, later ones move it,
  the last lifts it. A step that comes twice or late is left out, so no
  answer is remembered for it.
- **A refusal is not a broken helper.** What the phone refuses leaves the helper and its
  picture. A helper is replaced when it ended, didn't answer, or failed three times in a row.
- **Nessa has its own hand for when touch is switched off.** When another program on the
  Mac drives the same phone, such as Apple's Device Hub, iOS stops taking touches and keys
  the way serve-sim sends them. serve-sim says so and does nothing. Then the helper goes on
  with a small program inside the phone (`hand.m`) that adds a touch screen and a keyboard
  of its own, which that switch doesn't reach. It takes over in the middle of a finger and
  stays for as long as the helper lives. It is built once with the person's own Xcode, in
  about two seconds, because Apple's SDK comes with Xcode and not with Nessa. On a real Mac 152 of 152 touches landed while Device Hub opened and
  closed, as fast as serve-sim's.
- **The repair is for a phone that doesn't take Nessa's hand.** Only a person's screen sets
  it off. It restarts what draws the phone's screen, which closes the open apps and takes half a minute, so an
  agent's input never sets it off. Nessa's own screen asks for it each time it opens a phone
  and when touch is lost, because a phone that takes no touch is no use to the person.
- **Text is pasted, or typed by its keys when asked.** A paste takes any letter,
  but it replaces what the simulator's own clipboard held, and iOS can put a space
  before it when there is text already. Keys do neither, so a person's typing goes by
  keys (`byKeys`). Each key is waited for, so it is at most 200 letters. They reach only what a US keyboard has, and the rest is pasted.
  The text is in no log and no program's arguments.
- **What the Mac lacks is an answer, not an error.** The list says the first
  thing missing, so a screen can say what to do about it.

Rejected: serve-sim's own command for each call, since it needs the open port
and starts Node every time. A table of simulator states in Nessa, since the
person can turn one off in Apple's window at any time.

## How a call goes

```mermaid
sequenceDiagram
    participant C as Window, plugin or agent
    participant G as Gateway
    participant H as Helper for this simulator
    participant S as Apple's Simulator
    C->>G: simulators.start
    G->>S: turn it on, wait until it is ready
    G-->>C: it is on
    C->>G: simulators.getScreen
    G->>S: is it on?
    G->>H: start, the first time
    H->>S: what is on the screen?
    H-->>G: elements, each with a name
    G-->>C: elements
    C->>G: simulators.tap, element e5
    G->>H: tap e5
    H->>S: is e5 still there? then touch it
    H-->>G: done
    G-->>C: done
```

## Requirements

- **SIM-001** [test]: `simulators.list` answers every iOS simulator that can be used, with its id, name, system and whether it is on, those that are on first and then the newest system. At most 200 are listed and `complete` is false when some were left out.
  Required scenarios: ios-only, on-first, at-most-200
- **SIM-002** [test]: When something is missing the list names the first thing, in the order of [SIMSETUP-001](simulator-setup.md#requirements). The simulators that were found are still listed. A call that needs it then changes nothing and says the same.
  Required scenarios: each-missing-part, calls-refused
- **SIM-003** [test]: `simulators.start` turns a simulator on and answers when it takes taps: once Apple says it has started and its picture is no longer the start screen, and one and a half seconds more. A picture that can't be read is taken again. A start screen that stays, or pictures that can't be read, hold it 30 seconds at most, and the log says so. One turned off meanwhile is refused. One that is on is left as it is. Two starts turn it on once. One that takes longer than 3 minutes is answered as perhaps done, however it looks then, and so is a stop.
  Required scenarios: ready-when-answered, start-screen, start-screen-stays, turned-off-meanwhile, already-on, two-starts, too-slow
- **SIM-004** [test]: `simulators.stop` turns it off and ends its helper. It cuts a start short. What was asked before the stop and still waits is refused with `simulator_stopped`; what is asked after it is not. A start that was cut, or took too long, is turned off even while it still looks off, also by a later stop when the first could not find it.
  Required scenarios: stops-a-start, earlier-refused, later-runs, still-looks-off
- **SIM-005** [test]: `simulators.getScreen` answers what is on the screen, each element with a name, role, words, place and whether it can be used. Places are parts of the screen as it is seen, whichever way the phone is turned or folded, also when an app stays upright, sits small in the middle, or the system is in front. What is off the screen is left out. An answer too large for one call is cut at the end and says so.
  Required scenarios: elements, turned, cut-when-large
- **SIM-006** [test]: `simulators.tap` touches an element by name or a place. An element is looked up again right before the touch, and one that is gone or off the screen is refused with `simulator_element_gone` and nothing is touched. A tap at a place doesn't read the screen first. A name is good only for the helper that gave it: after another took over, it is gone. While what is on the screen can't be read, nothing is touched by name. The answer says where the finger touched, which is the middle of what is seen of an element, to about a point and as large as it was just before the touch, in the same parts of the screen as a place that is asked for. Right after a phone is opened it may not say its screen's size yet, or, when it folds, how far it is open. The first touch waits until it says both, and, when it folds, the same twice, up to 2 seconds.
  Required scenarios: by-name, by-place, gone-refused, helper-replaced, unread-refused, says-where, turned, settled
- **SIM-007** [test]: `simulators.drag`, `simulators.type` and `simulators.press` move a finger from one place to another, put text in the field that is in use by pasting it or by pressing its keys, and press the home or side button, or the delete or return key. A drag that begins at the bottom edge is told to iOS as one, so it goes home. A place means the same spot whichever way the phone is turned. When an app is drawn sideways and nobody told the helper which way, an element is not touched by name and the answer says to turn it upright. A finger that was put down is lifted, also when a step fails.
  Required scenarios: does-not-read-first, turned-phone, turned-elsewhere, no-accessibility, any-letter, by-keys, by-keys-broken, keys, finger-lifted, slow-phone, from-the-edge
- **SIM-008** [test]: Calls on one simulator run one at a time in the order they came. A call on one never waits for another simulator. One that waited 4 minutes, a stop too, is refused as busy and does nothing.
  Required scenarios: in-order, apart, too-long
- **SIM-009** [test]: A helper ends when Nessa does, also when Nessa is killed. One that ends by itself, or doesn't answer in time, or fails three calls in a row, is let go and the next call starts another. One that answered that something failed is kept until then. An input it may have done is answered as perhaps done, also when touch was switched off halfway.
  Required scenarios: ends-with-nessa, next-call-starts-another, perhaps-done
- **SIM-010** [test]: Only a process that has the run's secret is served by the helper, over a socket only this person of the computer can reach. No port is opened.
  Required scenarios: no-secret-refused, no-port
- **SIM-011** [test]: Every call asks Cedar for `simulators.manage`. A plugin can be given `simulators.read` (the list, a screen and the picture) and `simulators.change` (the rest), both everywhere, since a simulator belongs to the computer and not to a chat.
  Required scenarios: rights, member-refused
- **SIM-012** [test]: Turning one on or off is recorded twice under its request id: who asked and what it was before, ahead of doing it, and then how it ended, also when it fails. So who asked is kept when Nessa ends in between. A start whose first record can't be written is not done; a stop is. When any other record can't be written the caller is not told that it is done, but that it perhaps is. Text that is typed is never recorded.
  Required scenarios: start-and-stop-recorded, asked-first, record-fails, text-not-recorded
- **SIM-013** [eval]: A plugin that may use simulators lends its chat a tool, and the chat's agent reads the screen and taps an element with it.
  Required scenarios: agent-taps-through-a-plugin
- **SIM-014** [test]: A change with a request id that its caller used before is not done again: the caller gets the first answer, also while the first still runs. The same id for something else is refused. One that did nothing is forgotten, so asking again tries again. The last 1000 are remembered, in memory only, and one that still runs always is.
  Required scenarios: done-once, nothing-done-tries-again, id-reused, still-running
- **SIM-015** [test]: `simulators.watch` answers a ticket for the live picture of a simulator that is on ([live feeds](live-feeds.md)). Each packet is one byte that says what it is (1 how to read the pictures, 2 a whole one, 3 what changed, 4 a JPEG of the whole screen) and then its bytes, as serve-sim made them. The picture ends with a stop and with its helper. An input or a second picture that is refused leaves it as it is. Watching keeps no other call waiting.
  Required scenarios: packets, off-refused, ends-with-a-stop, refused-leaves-it, others-go-on
- **SIM-017** [test]: `simulators.getPicture` answers one picture of the screen as it is now, a JPEG whose long side is at most 1000 points and that fits one answer. Places in it are the same parts of the width and height as a tap's. It works when the screen's elements can't be read. One that is off is refused.
  Required scenarios: picture, fits-one-answer, off-refused
- **SIM-016** [eval]: A plugin's own page shows that the picture of a simulator arrives, and that it ends with a stop.
  Required scenarios: page-watches

- **SIM-018** [test]: `simulators.touch` puts a finger down, moves it and lifts it, one numbered step for each call, so the phone follows it as it moves. A step that comes twice, or after a later one, does nothing. One finger is down at a time: another one lifts the first. A finger that begins at the bottom edge and moves is told to iOS as from there. One that isn't heard of for 3 seconds is lifted where it was, and so is one that is down when any other input comes. A step after the lifting does nothing. One that rests at the bottom edge goes down after a quarter of a second, also as from the edge. A lifting that fails is tried once more, and when that fails too, the input that waited for it is refused.
  Required scenarios: follows, once, one-finger, from-the-edge, lifted, left-down
- **SIM-019** [test]: When Apple has switched touch off for a simulator and the phone doesn't take Nessa's own hand either, an input is refused with `simulator_touch_off` and the phone takes nothing. A text that was to be pasted may already be on its clipboard. `simulators.repair` switches it on again, waits until the phone's home screen has started anew, and starts a new helper for the next call. It closes the open apps. A repair that failed or was stopped half way is done in full the next time, unless Nessa saw the phone off in between. When touch was not switched off, or the phone takes Nessa's own hand, no app is closed and nothing is recorded. It only sees that the phone can be used, and replaces a helper that doesn't answer, so a screen can ask for it each time it opens a phone. When touch is switched off again at once, it is refused with `simulator_touch_off` and recorded as failed. It is done once for a request id, recorded before and after as a start is, and one that is off is refused. When the phone can't be checked after the repair, the answer says that it was perhaps done.
  Required scenarios: touch-off, repaired, nothing-to-repair, done-once, recorded, off-refused, repair-fails, taken-again
- **SIM-020** [test]: `simulators.fold` opens a phone that folds to an angle from 0 (closed) to 180 (flat), and `simulators.turn` turns a phone to be held one of four ways. A turn is answered once the phone says it is held so. Folding one that has no hinge is refused. The program that moves the hinge starts when the phone is opened, by asking for the angle it has, so the first fold doesn't wait for it. That is asked up to three times, each time for the angle the phone has then, and no more once a fold is asked; when none was taken, the next opening asks again. A fold the phone refuses is asked up to three times. The live picture says between its packets how the phone is held and folded: byte 5 and then JSON with `turn` (degrees to turn the picture by to see it upright), `orientation`, and `hinge` when it folds. It comes first and again after each change. serve-sim says an angle that was asked before the phone moves: it is passed on only when the phone says nothing else for a second. Touches are places in the picture as it is seen upright, on whichever screen is lit. A phone that folds is sent as whole JPEG pictures and not as video, because serve-sim's video encoder refuses the size of the inner screen.
  Required scenarios: folds, first-fold, turns, picture-says-how, unfolded
- **SIM-021** [test]: The list says which model a simulator is, whatever the person named it: the model's name, the size of its screen in pixels when it is held upright, and whether it folds. A phone that folds has the size of its outer screen. When Apple's files don't say, the list goes without it.

- **SIM-022** [test]: `simulators.getLook` says whether a phone that is on is light or dark and how large its text is, in Apple's twelve sizes, read from the phone each time and never remembered. `simulators.setLook` sets one of them or both; a call with neither is refused. When the second fails after the first was set, the answer says that something may have changed. A part the phone doesn't say is left out.
  Required scenarios: model
- **SIM-023** [test]: When serve-sim refuses a touch, a key or the side button because touch is switched off, the helper does the same step with Nessa's own hand, and everything after it. A finger that was down goes on where it is. The hand touches the screen that is lit, and lifts where the finger came down. Keys that serve-sim held are held on it too. When the refused step was the lift of a finger or key that serve-sim had put down, the answer is perhaps done. A program whose step the phone refused is ended, so nothing it held stays down. When the program in the phone ends, the next step begins another, and a step it ended in is answered as perhaps done. It is built once, and again only when Nessa brings another version. When it can't be built, or the phone doesn't take it or refuses its first step, or has no keyboard for it, touch stays off as in SIM-019. A refusal after it took steps means the phone let go, as when iOS restarts its touch service, so the next one is tried.
  Required scenarios: goes-on, lit-screen, ready, own-hand, refused-hand

## Cost

A list is one run of `simctl`, O(n) for n simulators, and at most two more of
Apple's programs when there are none. A call on a simulator is
one run of `simctl` when no helper is running, and one message to the helper. A
description is O(e) for e elements. A start takes a picture about once a second until
the start screen is gone, about 13 MB each, one at a time in a temporary folder. Nessa keeps one lock and at most one Node
process for each simulator that is in use.

## Not here

- Recordings. `getPicture` shows the outer screen of a phone that folds, also when it is open.
- Android.

## Not tried on a Mac

serve-sim knows how a phone is turned only when it turned it itself. A phone
turned upside down in Apple's window looks upright to it, so a place on it is
the wrong one. Turning a phone through Nessa comes with its screen.

When the phone's accessibility can't be read, nobody can tell whether it was turned.
A touch then goes to the place on the picture, as if the phone were as serve-sim says.

serve-sim's own native code prints to the program's output. The helper's answers go
through a pipe of their own, so nothing serve-sim prints can be taken for one.

A plugin's calls run one at a time, as any plugin's do. So its own stop waits
for its own start; a person's stop, or another plugin's, does not.

Nessa's own hand was tried on a Mac with an iPhone on iOS 26.5, 27.0 and 27.3, upright and
sideways, and with an iPhone Duo on iOS 27.3, closed, at 90 and 130 degrees and flat. Two
things iOS does there are not changed by Nessa:

- After iOS restarts its touch service, as a repair does too, a Duo no longer knows how far it
  is open. Closed, a swipe up no longer goes home. Open, apps are shown on the outer screen and
  taps are lost. A new helper that folds it shut and open again, or open and shut, mends both.
  Nessa doesn't do that by itself, and repairs only a phone that doesn't take its hand.
- The on-screen keyboard goes away at the first key or paste, as with any keyboard that is
  connected, and comes back when the hand ends.

An iPhone turned upside down keeps its home bar at the end where it was, and the other end
opens Notification Center. An Intel Mac was not tried.

The tests use a stand-in for `xcrun` and one for serve-sim. What serve-sim does
with a real phone was read in its source, not seen.
