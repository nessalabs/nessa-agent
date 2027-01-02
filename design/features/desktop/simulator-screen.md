# The simulator screen: a phone beside a chat

## User intent

Saurav, 2026-12-25: "can we create this screen", "whenever we have like a one
view we want to focus on", "make a really nice looking UI for a simulator", "just
one should be fine". 2026-12-26: "handle all like the starting the device, what is
present in the user's system, ... help users install them if not, with like button
presses". 2026-12-27: "lets support this as a native thing but still we can do the
work so any plugin can get the same level of access".

2026-12-30: "we see a touch sensation nicely with that hand and see where we clicked",
"also its superfast", "trace and find the bugs". The same day, about the small view
in a chat: "would be nice if we also had the ability to show in our threads using
simulator or later browser use to see it like this initially in the thread", "no need
for minimize button. I see the cross works fine".

2027-01-01: "i shoulnd thave to click on fix touch to fix tuch", "the phone 3d shape
also doesn't look good", "we can make the taps appear a bit subtle". The same day:
"when we first start, we check that if the touch is good or not ... we don't show the
screen until we are sure that it works", "you can have a placeholder screen", and "not
just touch, but like everything else, like what we need to run, like we check those and
then, have a starting screen".

Issues: [#2978](https://github.com/nessalabs/nessa-agent/issues/2978), [#3313](https://github.com/nessalabs/nessa-agent/issues/3313).

The calls are in [simulators](../gateway/simulators.md) and
[getting a Mac ready](../gateway/simulator-setup.md), the picture in
[live feeds](../gateway/live-feeds.md), and what stands beside a chat in
[something beside a chat](../agents/session-companions.md). This is the screen.

## Decisions

- **It is the big view, with the chat at its side.** Nothing new is opened. A
  chat's menu opens it before there is a phone. Once a phone stands beside the
  chat, the chat's button opens it too.
- **One phone.** The one beside the chat, else one that is on, else the newest
  iPhone. The others are behind its name.
- **Everything the screen knows comes from one list.** `simulators.list` is asked
  again and again while the screen is open. It keeps only what the person asked
  for here: which phone, and that it should start.
- **Start gets what is small by itself.** A phone and the helper are installed on
  the way. iOS is several gigabytes, so that is a button of its own.
- **What Nessa can't install has a link and is noticed when it is there.**
- **A phone is shown once it can be used.** Opening it does everything in one go: it
  installs what is missing, turns the phone on, mends touch if another program switched it
  off, and waits for the helper to answer. Until then one starting screen stands on the
  phone and says what is happening. So the person never meets a phone that is half ready,
  and there is nothing to press to mend one.
- **Losing touch later is not seen, or the same as opening.** Nessa goes on with
  [its own hand](../gateway/simulators.md#decisions), so mostly nothing is seen of it. On a
  phone that doesn't take that hand, the starting screen comes back by itself and the phone
  after it. Only when touch is taken again and again without one working
  press in between does it stop and say so, because each time closes the open apps.
- **A folding phone is one solid.** Its metal, glass and shadow are drawn together from one
  geometry, and the same numbers place the finger, the arrow and the outline over it and
  say what is under the pointer. Stacked page layers were tried first. Safari's engine
  shows the far side of a turned layer that holds a live picture, mirrored, and the edges
  between layers never closed.
- **The finger is told as it moves.** While one step is on its way only the newest place
  waits, so a slow phone is never behind.
- **The picture is drawn by the window, not by a player.** Each packet is waited
  for before the next is asked, so a slow window is never behind.
- **The agent's arrow follows what it did and never holds it up.** The tap is sent at
  once, so the arrow can arrive a moment after the phone has answered.
- **The small view only shows.** It is the same live picture above the chat's message
  box, for seeing what the agent does without leaving the chat. Using the phone is what
  the big view is for, so a press on the small one opens that. Its frame can hold
  another live view later, such as a browser.
- **A recording is made by the window from the picture it already draws.** So a phone
  that folds or turns stays in it, which serve-sim's own recorder can't do: it freezes
  when the size changes. An agent can't start one.
- **What is pointed at is a quote in the message.** The message box already holds quotes
  with a remark on each, so nothing new is stored or sent. The quote is plain words with a
  place, because a name from one reading may be gone when the agent reads the screen.
- **The cross hides, and nothing is lost.** The phone stays beside the chat and its icon
  stays in the message box. Opening the big view brings the small one back.
- **Only calls a plugin can have too.** Nessa's screen has no way in of its own. A
  plugin made for the test does the same with them
  ([LENT-012](../agents/lent-tools.md)).

Rejected: opening the phone by itself when an agent starts one, which would cover
what the person is doing.

## State and order

| Order | Result |
|---|---|
| Start is pressed, and the phone or helper is missing | It is installed first, then the phone starts |
| Start is pressed, and something Nessa can't get by itself is missing | The screen shows that, and Start is forgotten |
| A phone is on, and its helper is missing | The helper is installed by itself. If that fails, it says why and offers Start |
| A phone is on, but was not checked from here yet | It is checked and mended first. Its picture is asked for after that |
| Another phone is put beside the chat while one is checked by itself | The one beside the chat is shown and checked |
| The phone goes off while it is checked | The screen offers Start, and a late answer changes nothing |
| The finger moves while the last step is on its way | Only its newest place is sent next |
| A step of a finger is refused | The rest of that finger is left out |
| The view closes with a finger down | The phone lifts it after 3 seconds |
| Touch is switched off, and the phone takes Nessa's own hand | Every touch goes on, and nothing is shown of it |
| A touch or key is refused because touch is switched off | The phone is checked and mended again, with "Bringing touch back" on it. What was refused isn't sent again |
| That happens a third time with no working touch between | It stops, says that another app keeps switching touch off, and offers Start |
| The phone is mended while it was bent or turned | The starting screen stands on it as it was, and it comes back so |
| The picture is broken and something was refused | What is said is about the picture |
| The view closes while the phone starts | The phone starts anyway. It stands beside the chat once the view is open again |
| The view closes while the helper is still installed | The install goes on, and Start is pressed again after it |
| Another phone comes on while one is started | The one that was pressed is started and shown |
| An install that Start began is gone, and the part is still missing | Start says so and is there again |
| A list comes back after a later one, or was asked before a start or a turn off was answered | It is left out |
| A phone is turned off, and another is picked meanwhile | Only the one turned off leaves the chat |
| The view opens before the chat is known | No phone is chosen until it is |
| The phone is turned off in Apple's window | The next list shows it, and the screen offers Start |
| The picture breaks | It is opened again after 1, 2 and 4 seconds, then by a press. The waits start over once a picture has held for 10 seconds |
| Another phone is picked while a picture comes | The first picture is closed before the other is asked for |
| The person removes the phone from the chat | The view closes and the phone stays on. It isn't put back until it is opened again |
| A key is held | It repeats only as fast as the phone takes it, and stops when it is let go |
| Keys come faster than the phone takes them | Letters that wait are sent together, in order with taps and buttons |

## Requirements

- **SIMVIEW-001** [test]: A chat's menu has "Open Simulator". It opens the big view with the chat at its side, also when no phone stands beside the chat yet. A chat of another person's, or one that has not begun, doesn't have it.
  Required scenarios: opens-from-the-menu, not-for-a-shared-chat, not-for-a-guest
- **SIMVIEW-002** [test]: While something is missing that Start can't get, the screen names it, says what comes after, and has one button for what can be done now. It goes on by itself when the thing is there.
  Required scenarios: each-missing-part, goes-on-by-itself
- **SIMVIEW-003** [test]: iOS downloads after a press, shows how far it is, can be cancelled, and says why it failed with a way to try again.
  Required scenarios: download, cancel, download-failed
- **SIMVIEW-004** [test]: Start installs a missing phone and helper, turns the phone on, and puts it beside the chat under its name. A failure is said in plain words and Start is there again. A phone that is on without its helper gets it by itself.
  Required scenarios: already-on, installs-first, beside-the-chat, start-failed, another-came-on, focus
- **SIMVIEW-005** [test]: The one shown is the phone beside the chat, else one that is on, else the newest iPhone. Another can be picked by name, and the picked one is put beside the chat when it is on. A pick holds until someone else puts another phone there, not when one this screen put there arrives late.
  Required scenarios: which-one, picked, placed-late, chat-first, not-put, closed-first
- **SIMVIEW-006** [test]: The live picture fills the phone in its own shape. One that breaks is opened again after 1, 2 and 4 seconds, and then only when asked. It is closed with the view, with the phone, and before another is opened.
  Required scenarios: drawn, opened-again, gives-up, words, closed
- **SIMVIEW-007** [test]: A press on the picture puts a finger down at that place, moves it as the pointer moves, and lifts it with the press. A finger that rests is told each second. The pointer is a hand, and a soft round mark without an edge shows where the finger is and where it was lifted. Letters go to the phone as presses of their keys, pasted text as a paste, delete and return as their keys. They reach it in the order they were made, one at a time.
  Required scenarios: spot, follows, latest-place, finger-stays, letters-together, in-order, held-key, pasted, by-keys, within-limits
- **SIMVIEW-008** [test]: Home, Lock, Rotate, Screenshot, Record and Point at something are under the phone. Turning it off is in the phone's menu, and takes it from the chat.
  Required scenarios: buttons, turned-off, late-answer, another-picked
- **SIMVIEW-010** [test]: An icon at the top says what the chat's agent may do with the phone: use it, only look, or nothing. A press on it opens the three to choose from. It is there only while a phone stands beside the chat, and starts at use. A choice and a change of phone made before the other is saved are both kept.
  Required scenarios: named, chosen, not-saved, only-beside, phone-changed-meanwhile, chosen-while-placed, changed-elsewhere, removed-while-saving
- **SIMVIEW-012** [test]: When the chat's agent taps or drags, a gray glass arrow goes to that place on the phone, and the place shows a touch. When it tapped something by its name, the arrow goes there once the phone has said where that was. It comes in where it is first used, follows a drag, and leaves 6 seconds after the last one, whatever else the agent does. What was done before the view opened is not shown. Its size follows the phone's: smaller on a small one, and never large enough to hide what it points at. It is the same for everyone and has no choices.
  Required scenarios: tap, tap-item, drag, leaves, not-the-past, other-tools, no-motion
- **SIMVIEW-011** [eval]: The chat's agent takes a picture of the phone and taps it from its shell, its arrow shows where, and it only looks once the person says so.
  Required scenarios: agent-uses-the-phone
- **SIMVIEW-013** [test]: When touch is switched off on a phone that is shown and its inputs are refused, the phone is mended by itself and shown again, with no press. After three losses with no working touch between, it stops, says that another app keeps switching touch off, and offers Start.
  Required scenarios: by-itself, gives-up
- **SIMVIEW-024** [test]: A phone's picture is asked for and shown only once everything it needs was found to work: the phone is on, its helper is installed and answers, and touch is taken. Until then, and until the first picture, a starting screen stands on the phone in its own shape and says in a few words what is happening, and after a while that it can take longer. What fails is said in plain words, with Start. The small view in a chat shows the picture of a phone that is on without this, because it takes no touch.
  Required scenarios: checked-first, says-so, not-ready
- **SIMVIEW-025** [eval]: A person starts a phone whose touch another program switched off, and their first tap lands. Touch is switched off again while the phone is shown, and it comes back with nothing pressed. On a phone that takes Nessa's own hand, every tap lands and the phone stays on the screen.
  Required scenarios: touch-comes-back, touch-comes-back-webkit, touch-goes-on, touch-goes-on-webkit
- **SIMVIEW-014** [test]: A phone that folds is drawn as one solid of two halves around the hinge, in its own shape, and bends as far as the phone says it is open. Only the faces turned to the person are drawn. Closed, Book and Open bend it there, a slider bends it anywhere and says how far in percent. A press on a button or on the slider's line bends it smoothly, a drag follows the hand, and with reduced motion it is there at once. Only the button that was pressed looks chosen while it moves. While it moves the screen shows what was asked. It shows what the phone says once the phone has stayed there half a second, was refused, or said nothing for 4 seconds. A press lands on what is under the pointer at every angle, and only on the screen that is lit and seen. iOS decides which screen is lit, not the angle: when the lit one still faces away a moment after the bend has settled and the slider is let go, the phone turns to it, though never when closed or flat, and the percent stays what the phone says. The other screen goes dark then. iOS fades a screen out before it leaves it and in when it comes, so while the phone bends a picture much darker than the one shown is not drawn, for 0.8 seconds at most. A phone that doesn't fold has none of this. Each half is drawn as large as it is seen, so its text can be read when it is tilted and small.
  Required scenarios: own-shape, bends, slides, latest-angle, touch-lands, lit-side, keeps-its-picture, asks, refused, only-folding, sharp, glides
- **SIMVIEW-015** [test]: Rotate turns the phone a quarter, one way round. The phone is drawn as it is held, also while it is off, and touches are said as the person sees it.
  Required scenarios: turns, as-held, touch-turned
- **SIMVIEW-016** [test]: Screenshot puts a picture of the phone, upright as it is seen, into the chat's message box, and says that it did or why not. Nothing is sent by it.
  Required scenarios: added, refused
- **SIMVIEW-027** [test]: A phone whose picture comes as single JPEGs, as the folding one's does, has each of them read away from the page, in a worker. Reading one takes longer than the page has between two of its own frames, so reading it on the page stops the fold, the glide and every press meanwhile. Where a worker can't be had or breaks, the page reads them itself. A closed picture reads nothing more.
  Required scenarios: aside, here, closed, drawn

- **SIMVIEW-022** [test]: Record films the phone until it is pressed again and puts the video into the chat's message box, as Screenshot does with a picture. The time runs in the top row, so the button stays where it was pressed. The phone stays whole in one frame when it turns or folds, with black around it. It ends by itself after 3 minutes, also while the window is hidden, and sooner when the video is as large as a message can carry, and what it has is kept when the view closes or the phone goes off. When it can't record, it says so. It has no sound, and shows neither the finger nor the agent's arrow.
  Required scenarios: added, refused, whole-phone, ends-by-itself, fits-a-message
- **SIMVIEW-023** [test]: With Point at something, a click on the picture touches nothing. It puts what is there into the chat's message box as a quote: what it is, its words, what it holds and where it is, so the agent can find it. The smallest thing under the pointer is outlined and named in the top row, never the whole screen. The arrow keys go from thing to thing, return takes one and Escape leaves from wherever the focus is, with the view still open. A menu that is open takes Escape first. The screen is read again a second after each reading, and at once when the phone turns or folds. A click or return reads it once more and means what is there then, so a screen that just changed is never quoted as it was. Where nothing is known, the quote says the place. When a screen has more than the gateway tells, a thing found by a click is named with “or something in it” and the place of the click. It ends with one pick, the message box takes what is typed next, and nothing is sent by it.
  Required scenarios: added, no-touch, smallest, words, by-keys, read-again, at-the-click, unread, cut-short, no-room
- **SIMVIEW-009** [eval]: A person opens the simulator from a chat, starts the phone, sees its picture, taps it, points at something for the message, and finds it behind the chat's button.
  Required scenarios: person-uses-the-phone
- **SIMVIEW-018** [test]: A button under the phone sets it to light or dark, and its text to one of five of Apple's sizes. The menu reads the phone each time it opens and marks nothing until it has answered. A phone with a size between two of the five is marked at the smaller one. A change the phone didn't take is said in the top row.

- **SIMVIEW-019** [test]: While the phone beside a chat is on, the chat shows it small and live above the message box, in its own shape and as it is held, with the agent's arrow. It takes no touch. It comes once there is a picture. It is not there for a phone that is off or not ready, for a guest, in a chat of another Nessa, when the picture may not be seen or was given up, or where the chat is narrower than 520 or lower than 560 pixels. A picture that isn't there is closed. At its end the chat leaves room for it, so it never covers the newest words, and it scrolls the chat as the words do.
  Required scenarios: shown, own-shape, only-while-on, gone, room, never-in-the-way
- **SIMVIEW-020** [test]: Pointing at the small view, or moving the keys into it, shows a frame with the phone's name, a button that opens the big view and a cross. A press on the picture opens the big view too. While any big view is open the small one is away. The cross hides it in that chat until its big view is opened again or the window is opened anew.
  Required scenarios: opens, hidden
- **SIMVIEW-021** [eval]: A person sees the phone in the chat after closing the big view, sees where the agent taps, opens the big view from it, hides it, and has it back after opening the phone from the message box.
  Required scenarios: person-watches-in-the-chat
- **SIMVIEW-017** [eval]: A person opens a folding phone from a chat, taps its outer screen, bends it open, taps the inner one, turns it, puts a picture and a video of it in the message, sends them, and sees the video play. In WebKit the check leaves the video out.
  Required scenarios: person-folds-the-phone, folds-webkit

## Who owns what

| Fact | Owner |
|---|---|
| Which phones there are, what is on, what is missing, how far an install is | `simulators.list` |
| Which phone stands beside a chat | the chat's companions, in the gateway |
| What the chat's agent may do with it | the same companion, by its `lends` |
| Which phone this screen shows, and what was asked of it here | `src/desktop/simulators/model/phone-session.ts` |
| In which chats the small view is hidden | `src/desktop/workspace/model/chat-details.ts`, in the window alone |
| Where the agent's arrow is | `src/desktop/simulators/model/agent-touch.ts`, from the companion's last use |
| How far a phone is open and how it is held | the phone, told with its picture |
| What was asked of the hinge until the phone answers | `src/desktop/simulators/ui/use-fold.ts` |
| Which side of the phone is seen once the bend has settled | `src/desktop/simulators/ui/use-seen-fold.ts` |
| Where each face is, and what is under the pointer | `src/desktop/simulators/model/fold-space.ts` |
| The shape of the metal and its edges | `src/desktop/simulators/model/phone-solid.ts` |
| Whether a phone that is on was checked from here | `src/desktop/simulators/model/phone-session.ts` |
| Whether touch is switched off, and mending it | the gateway, by `simulators.repair` |
| What is being recorded, and for how long | `src/desktop/simulators/ui/use-film.ts`, with the limits in `model/film.ts` |
| What is on the screen | the phone, by `simulators.getScreen` |
| What is pointed at | `src/desktop/simulators/ui/use-pointing.ts`, with `model/things.ts` |
| What was pointed at, once picked | the chat's message, as a quote |
| Where the finger is, step by step | `src/desktop/simulators/model/touch.ts` |
| When a broken picture is opened again | `src/desktop/simulators/model/picture-retry.ts` |

## Verification

- SIMVIEW-001: `src/desktop/workspace/ui/chat-views/open-simulator-item.test.tsx` and `chat-views.test.tsx` beside it.
- SIMVIEW-002: `src/desktop/simulators/model/setup-steps.test.ts`, `phone-session.test.ts`, and `ui/simulator-view.test.tsx`.
- SIMVIEW-003: `model/setup-steps.test.ts` and `ui/simulator-view.test.tsx`.
- SIMVIEW-004: `model/phone-session.test.ts`, `adapters/gateway/simulators.test.ts` and `ui/simulator-view.test.tsx`.
- SIMVIEW-005: `model/phones.test.ts`, `model/phone-session.test.ts` and `ui/simulator-view.test.tsx`.
- SIMVIEW-006: `model/picture-retry.test.ts`, `model/picture-packet.test.ts`, `adapters/gateway/simulators.test.ts` and `ui/simulator-view.test.tsx`.
- SIMVIEW-007: `model/touch.test.ts`, `model/phone-inputs.test.ts` and `ui/simulator-view.test.tsx`.
- SIMVIEW-008: `ui/simulator-view.test.tsx` and `chat-views.test.tsx`.
- SIMVIEW-009: `verification/eval/desktop/stories/simulator-beside-a-chat.ts`, with a stand-in for Apple's programs.
- SIMVIEW-018: `model/look.test.ts`, `adapters/gateway/simulators.test.ts` and `ui/simulator-view.test.tsx`.
- SIMVIEW-017: `verification/eval/desktop/stories/simulator-that-folds.ts` and `simulator-that-folds-webkit.ts`, with the same stand-in.
- SIMVIEW-024: `model/phone-session.test.ts` and `ui/simulator-view.test.tsx`.
- SIMVIEW-025: `verification/eval/desktop/stories/simulator-touch-taken.ts`, `simulator-touch-goes-on.ts` and the `-webkit` story of each, with the same stand-in.
- SIMVIEW-012: `model/agent-touch.test.ts`, `ui/simulator-view.test.tsx` and `workspace/ui/chat-views/chat-simulator.test.tsx`.
- SIMVIEW-013: `model/phone-session.test.ts` and `ui/simulator-view.test.tsx`.
- SIMVIEW-014: `model/fold.test.ts`, `model/fold-space.test.ts`, `model/phone-solid.test.ts`, `model/glide.test.ts`, `adapters/browser/fold-screens.test.ts`, `model/phone-inputs.test.ts`, `adapters/gateway/simulators.test.ts` and `ui/simulator-view.test.tsx`.
- SIMVIEW-015: `model/held.test.ts`, `model/fold.test.ts`, `model/picture-packet.test.ts` and `ui/simulator-view.test.tsx`.
- SIMVIEW-016: `ui/simulator-view.test.tsx`.
- SIMVIEW-010: `workspace/ui/chat-views/chat-simulator.test.tsx`.
- SIMVIEW-027: `adapters/browser/still-reader.test.ts` and `adapters/browser/phone-picture.test.ts`.
- SIMVIEW-022: `model/film.test.ts` and `ui/simulator-view.test.tsx`.
- SIMVIEW-023: `model/things.test.ts`, `adapters/gateway/simulators.test.ts`, `ui/simulator-view.test.tsx` and `workspace/ui/chat-views/chat-simulator.test.tsx`.
- SIMVIEW-019: `workspace/ui/chat-views/chat-corner.test.tsx` and `model/phones.test.ts`.
- SIMVIEW-020: `workspace/ui/chat-views/chat-corner.test.tsx` and `workspace/model/chat-details.test.ts`.
- SIMVIEW-021: `verification/eval/desktop/stories/simulator-in-a-chat.ts`, with the same stand-in.
- SIMVIEW-011: `verification/eval/desktop/stories/agent-uses-the-simulator.ts`, with the same stand-in.
- Every situation is drawn by `ui/simulator-view.states.tsx` and `workspace/ui/chat-views/chat-corner.states.tsx`.

## Not here

- Typing with an input method, such as Chinese. An accented letter that has one key
  on the person's keyboard is pasted, and iOS can put a space before it. Such text is
  best pasted whole.
- A phone for a chat that runs in the cloud.

## Tried on a Mac

On 2026-12-27, with macOS 26.6, Xcode 27.3 and an iPhone 17 on iOS 27.0, in Chrome
and WebKit: the first start took 28 seconds, later ones 5. The picture came at
about 60 frames a second while something moved. Not tried: the desktop app's own
window, an iPad, and an older iOS.

## Cost

One list each second while something is under way, else one every 4 seconds, only
while the view is open and the window can be seen. A list is O(n) for n phones. The
picture keeps one decoder and one canvas. A folding phone has three more canvases,
one for each face, and each picture is copied to the face that is lit.
