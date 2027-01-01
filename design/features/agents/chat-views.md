# Small views in the chat

## User intent

An agent can put a small live view in the chat: a timer, a message to approve,
or a small tool it made. The person reads it at a glance and presses a button
instead of typing. An agent uses a ready-made view when one fits and makes its
own when none does.

Sources:

- Issue: nessa-agent#3277.
- Agreed with Saurav on 2026-12-29 and 2026-12-30: the
  [mock](https://claude.ai/artifact/Cu8FnTsotWertUu35ApHXp) and the
  [plan](https://claude.ai/artifact/Udk77dQyxZnACCEPW5SsoK).
- State pages: [a view and its presses](../../../docs/state/services/gateway/agent-view.md),
  [a timer](../../../docs/state/services/gateway/view-timer.md),
  [editing a message](../../../docs/state/services/desktop/chat/edit-a-message-in-its-card.md) and
  [keeping a page](../../../docs/state/services/gateway/kept-pages.md).

## Observations and assumptions

- A question with choices already has an owner, `ask_owner`
  ([settling an ask](decision-settlement.md)), and steps have one,
  `update_plan`. Both get a new look and no second record.
- A page the agent wrote already has an owner, the
  [artifact store](../gateway/artifact-store.md). A view names the artifact and
  its version and never holds the page.
- A view belongs to its chat. It is saved in the session journal, so an agent
  that resumes and a window that opens later see the same view.
- A press from any window reaches the same gateway. The window may be behind,
  so it says which version it showed.
- The gateway's alarms exist for workflows today. The timer uses that owner.

## Out of scope, decided

- A button in an agent's own view can only send its answer to the agent. It
  cannot run a tool or reach the network.
- A permission request is never drawn in a view.
- A press never interrupts a running turn.
- A timer that ends starts no agent turn.

## Requirements

- **CHATVIEW-001** [model]: A press counts only for the version of the view that the person had on screen, while it was open, and at most once per version.
  Model rules: gateway-agent-view#OnlyWhatWasOnScreen, gateway-agent-view#OnePressPerRevision, gateway-agent-view#OneAnswerPerPress
- **CHATVIEW-002** [model]: An accepted press gives the agent exactly one turn, also when the gateway stops right after taking it. A refused press gives none.
  Model rules: gateway-agent-view#TurnOnlyForAcceptedPress, gateway-agent-view#OwedTurnCanStart
- **CHATVIEW-003** [model]: An answered view opens again when the agent changes it or when the press's turn ends, so it never stays stuck, and an ended view stays ended. A card whose text went out opens again only when the agent changes it.
  Model rules: gateway-agent-view#AnsweredNamesItsLiveTurn, gateway-agent-view#AnsweredCanOpenAgain, gateway-agent-view#EndedStaysEnded, gateway-agent-view#SentStaysClosed
- **CHATVIEW-004** [model]: Deleting the chat ends its views, its unsent presses and its timers.
  Model rules: gateway-agent-view#NothingRunsInADeletedChat, gateway-view-timer#DeletedChatHasNoTimer
- **CHATVIEW-005** [model]: A timer rings once in each run and never early. One that ended while the gateway was off rings when the gateway is back.
  Model rules: gateway-view-timer#NeverRingsEarly, gateway-view-timer#RingsAtMostOnce, gateway-view-timer#AlarmIsForTheRunningTimer
- **CHATVIEW-006** [model]: Pause, Resume, Cancel and Undo act only on the timer the person saw. A stopped timer keeps its time left, and Undo works only for a short while. One that rang can be put away, given five more minutes or started again.
  Model rules: gateway-view-timer#AppliedToWhatWasSeen, gateway-view-timer#StoppedTimerKeepsItsTime, gateway-view-timer#UndoOnlyInItsWindow, gateway-view-timer#RunsForItsWholeLength
- **CHATVIEW-007** [test]: A view stays with the turn that first showed it, in the main window and in the panel, and the call that made it is no step of its own. Once answered or ended it is a small card without buttons. A call that was refused stays a step, so the person sees that something failed.
- **CHATVIEW-008**: A press is the person's own message: the words the button carries, saved with the view, its version and the button. It always waits its turn, and the agent is told which button it was. The same press sent again is the same message, and one message never stands for two buttons.
  Required scenarios: press-goes-to-the-agent
  Tier: merge
- **CHATVIEW-009** [test]: A press the gateway refuses sends nothing: in the panel its message is taken back and the person reads why; in the main window it stays as an unsent message that says why and offers to send it again or dismiss it. What they were typing is left alone in both.
- **CHATVIEW-010** [test]: The gateway saves a view and the press on it with the chat, and refuses a saved one that breaks its limits instead of drawing it.
- **CHATVIEW-011** [test]: Only the chat's own agent shows, changes or ends its views, by the `view.show` policy, at most four in one turn. Each view offers only a kind that both windows can draw, and each tool shows only what its name says.
- **CHATVIEW-012**: The panel shows an agent's plan as one card under the answer that set it: how far it is, the step it is on, and every step on request. Once that work is over it is a small card that says whether every step was done, which one failed or where it stopped. The calls that set the plan are no steps of their own.
  Required scenarios: plan-shows-in-the-panel
  Tier: merge
- **CHATVIEW-013** [test]: The panel asks for an agent's decision on the question card ([PANELASK-019](../desktop/panel-permission-question.md)). The recommended option is marked and says why.
- **CHATVIEW-014** [test]: The agent sets a timer with a name and a length of up to a day. It cannot change one afterwards, only end it, which cancels it. A timer the turn has no room for never runs.
- **CHATVIEW-015** [test]: A timer is one bar with the time left, Pause and Cancel, the same in the main window and in the panel. When it ends, the same bar says so in the same place, and once put away it is a small card. A press that did not arrive says so and can be tried again.
- **CHATVIEW-016**: When a timer in a chat that is not archived rings, the computer shows one notice that names it, wherever the person is looking, and takes it back once the timer is put away. The card is the same timer in both windows, also after the gateway was away.
  Required scenarios: timer-rings-once
  Tier: merge
- **CHATVIEW-017** [model]: A person can change a message in its card before pressing a button. The press carries exactly the words the card showed, and the card shows them afterwards in both windows, also when it opens again.
  Model rules: desktop-chat-edit-a-message-in-its-card#SentIsWhatWasShown
- **CHATVIEW-018** [model]: What a person typed into a card stays until they send it, take it back or the card ends, and it never comes back once sent. When the agent changes the message meanwhile, the card keeps the typing and says that the message changed.
  Model rules: desktop-chat-edit-a-message-in-its-card#TypingIsKept, desktop-chat-edit-a-message-in-its-card#SentWordsDoNotReturn
- **CHATVIEW-019**: The gateway takes changed words only on a press of a message card and within that card's limits, saves them with the press, and gives them to the agent beside the button's answer.
  Required scenarios: edited-message-reaches-the-agent
  Tier: merge
- **CHATVIEW-020** [test]: An agent can show a page it made only when the page is one of this chat's artifacts, is HTML and is at most 256 KiB. The card keeps the version that was newest when it was shown, reads exactly those bytes, and always says that the agent made it. A page that cannot be read says so and can be tried again.
- **CHATVIEW-021** [test]: A page shows in both windows and can only draw. It has no network, opens no link or window, moves no window elsewhere and sends nothing to the chat. One that takes the keyboard without being pressed gives it back at once, and one that keeps trying is closed and says so. It is drawn in the colours of the window, also when those change. The buttons that answer the agent are ours, under the page.
  Required scenarios: page-shows-and-cannot-act, page-shows-and-cannot-act-webkit
  Tier: merge
- **CHATVIEW-022** [test]: One page is live at a time in a window. Only the newest one in the chat opens by itself. Every other one is a small card with its name and Open, and its buttons for the agent come with the open page. An answered or ended one is a small card that runs nothing.
- **CHATVIEW-023**: An agent knows from its first message how to ask the person a question, show a card, set a timer and mark a spot on the screen. It does not have to look those tools up first.
  Required scenarios: timer-without-looking-it-up
  Tier: merge
- **CHATVIEW-024** [test]: A message card always has two buttons, Send and Cancel. Nessa gives them, not the agent: a call that brings its own is refused, and the agent only says whether Send sends the message as a text. Cancel can be pressed also while the words are empty or too long, and a cancelled card says "Not sent", also once its agent ended it. The answer to its call names the buttons the card has, so it never speaks of one that is not there.
- **CHATVIEW-025**: Timer and message cards stay compact in the panel, also in one narrower than a person can make it: no wider than 336 pixels, a timer on one line of at most 64 pixels at the panel's narrowest and on two below that, every button inside the card, none over another, and nothing cut off.
  Required scenarios: cards-stay-compact, cards-stay-compact-webkit
  Tier: merge
- **CHATVIEW-026** [model]: The dots of the kept pages are the list the gateway told last, on every connection. A deleted page has no dot, and a page that loses its dot leaves the screen.
  Model rules: gateway-kept-pages#KeptIsThere, gateway-kept-pages#WithinLimit, gateway-kept-pages#OnScreenIsKept, gateway-kept-pages#Settled
- **CHATVIEW-027** [test]: A person keeps at most eight pages, in the order they were kept. The ninth is refused with words and nothing is dropped. Keeping a newer card of a kept page moves that dot to the newer version. Only a page the person may read can be kept. Only a person's own window reads and changes a list, and only that person's: a plugin, a guest, a visitor and a paired device are refused.
- **CHATVIEW-028**: Keep on a page's card in the panel gives the page its own dot. The dot opens it at full height, starting afresh each time, with no buttons for the agent and no composer. Closing the dot removes the page from the panel, and the card offers Keep again. The shortcut that closes a tab only goes back to the chat.
  Required scenarios: keep-a-page-in-the-panel
  Tier: merge
- **CHATVIEW-029** [test]: While the panel's chat has a card that waits for the person and is out of view, one pill above the message box stands for it: a rung timer first, then the timer that ends next, then the rest in the chat's order. The others, and messages that wait to be sent, are behind one "+N" beside it. With no such card, waiting messages have the pill. An agent's page gets none, since only one page is live at a time. A card the person already answered gets none, also when the agent leaves it open. Pressing a pill opens the card itself above the message box, where it works as in the chat; Escape, a press elsewhere, or the card coming into view closes it. Once answered it leaves after a moment, and a cancelled timer after six seconds, so Undo is at hand; in the chat Undo stays longer. A pill stays as it is while its card is only partly in view.
  Required scenarios: what-waits, most-urgent-first, no-flicker, not-measured-yet, only-out-of-view, opens-the-card, the-rest-behind-one-pill, closes, settled-card-leaves, waiting-messages
- **CHATVIEW-046** [test]: The pill of a card, and its row behind "+N", have a cross that hides it (Saurav, 2027-01-01: "there's no way for me to cross them or cancel them if I don't want them"). Only the pill goes: the card stays open in the chat, and the agent hears nothing. It stays hidden after Nessa is opened again, and comes back when the agent changes the card or its timer rings. Messages that wait to be sent have no cross, since each is taken back in their own list.
  Required scenarios: only-the-pill-goes, one-of-the-rest, back-when-it-changes, stays-hidden
- **CHATVIEW-030**: From the panel against a real gateway, a person sends a message from the card above the message box after its place in the chat has scrolled away, and the agent hears that button's answer. The pill of a second message goes with its cross, and that message stays open in the chat.
  Required scenarios: act-on-a-card-out-of-view
  Tier: merge
- **CHATVIEW-031** [test]: An agent shows one number that answers the person as a card: the number, what it is, and when it holds and where it comes from when the agent says so. It has no buttons and waits for nobody, and the agent can change it.
- **CHATVIEW-032** [test]: Once every step of a turn's plan is done, the panel's plan card becomes the first number that turn showed, in the same place, with the steps on request. A finished plan without a number is one quiet line. A plan that stopped or failed stays a card that says so.
- **CHATVIEW-033**: In the panel against a real gateway, a plan's card turns into the number its agent showed, and it stays compact in every state: no wider than 336 pixels, with nothing cut off or outside the card.
  Required scenarios: plan-turns-into-the-number
  Tier: merge
- **CHATVIEW-034** [model]: A card of a pull request asks for its checks only while it is on screen in a window that shows, one read at a time. Once it learns of another GitHub sign-in it shows nothing the former one read, and until the pull request is merged a card on screen always reads again.
  Model rules: desktop-chat-pull-checks-card#StartsOnlyWhileSeen, desktop-chat-pull-checks-card#OneReadAtATime, desktop-chat-pull-checks-card#NeverGoesBack, desktop-chat-pull-checks-card#ShownIsOfThisSignIn, desktop-chat-pull-checks-card#NeverLeftWaiting
- **CHATVIEW-035** [test]: An agent only names the pull request a card is about. Its title and its checks come from GitHub, so a card never says that checks passed because an agent wrote so, also once the agent ended it. It gives a number only when every check was told. What cannot be read says why, and a person who may not read it sees its name and a way to open it.
- **CHATVIEW-036**: A card of a pull request counts its checks while one runs and is a small card once none does, in both windows. Pressing it opens the pull request.
  Required scenarios: pull-checks-in-a-card
  Tier: merge
- **CHATVIEW-037** [test]: An agent shows the weather of a place for two to eight whole hours in order, or one flight that lands after it leaves. Every time carries the offset of its place, and neither card has buttons for the agent.
- **CHATVIEW-038** [test]: A weather card stands on the hour that is now until the person picks another, and tells times on the clock of its place, with the day when that is not today there. An hour after its last hour it is one small card by itself.
- **CHATVIEW-039** [test]: A flight card counts down to when it leaves, then to when it lands. It says that a flight landed only when the agent was told so: past its time it was due to land. Landed, due, cancelled or ended, it is one small card.
- **CHATVIEW-040** [test]: The picture behind a card moves only while the card is on screen in a window that shows. A card has at most one drawing surface and one loop, gives both up when it leaves, stands still when the person asked for less motion on the computer or in Nessa, and shows a plain colour where the picture cannot be drawn.
- **CHATVIEW-041**: In the panel and in the main window against a real gateway, an agent's weather card answers a press on an hour, and its flight card becomes small when the agent says that it landed.
  Required scenarios: weather-and-flight, weather-and-flight-webkit
  Tier: merge
- **CHATVIEW-042** [test]: A message card always shows the number or address the agent gave for the person, also once it is answered or closed. The name and the picture beside it come from the person's own Contacts, never from the agent. It says when that number is not in their Contacts, or is saved there without a name, and names those who share it: up to five, then "or others". Every card that is shown asks Contacts again, and shows what they last said until they answer. A card shown while the window is not connected asks once it is. When they never answered, and when they can't be read, the card shows what the agent wrote. The card of a text message looks like the Mac's own notice of one: the Messages icon on the photo, the name, the number, then the words. A picture that can't be drawn becomes the first letter of the name.
- **CHATVIEW-043**: In the panel and in the main window against a real gateway, a message card shows the picture, the name and the number of the person it goes to, and says when a number is in nobody's card.
  Required scenarios: person-on-a-message-card
  Tier: merge
- **CHATVIEW-044** [test]: A button that sends is one button of a message card that shows an email address or a whole number with its `+` and country code, and no subject. Only the person's press sends, and what goes out is the words and the number the card shows. The card says "Sent" only once the text went out. When it did not, or nobody can say, the card stays, says so in one line, and keeps the words. One record, kept by what the agent last wrote on the card, says how its text stands, and every press and change asks it. The agent hears the answer only once that record says that these words went out, whichever window or device pressed. While the text goes out, no other button is taken and the agent can't change the card. Once it went out, only the button that sends is still taken, to tell the agent, and the agent can change the card once it heard. So what the agent last wrote on a card goes out at most once, and Cancel is never heard for a text that went out.
  Required scenarios: one-press-one-text, not-sent, words-shown, only-once-it-went-out, stays-closed, one-record
- **CHATVIEW-045**: In the panel against a real gateway with a stand-in for Messages, a press on Send that macOS refuses leaves the card open and tells the agent nothing. The next press sends the person's changed words to the number shown, once, and then the agent hears it.
  Required scenarios: send-from-a-card
  Tier: merge

## Plan

Each step adds its own rules here, with the checks that prove them, in the pull
request that builds it.

- [x] `late-answers` An answer pressed in the panel names its question ([DSET-011](decision-settlement.md#requirements)).
- [x] `models` This file, the two state pages and their models.
- [x] `components` One component set in Nessa UI, for our views and for agents' pages.
- [x] `record` The view in the journal and on the wire, `show_view`, the press, and the first kind drawn in both windows: a message to approve.
- [x] `drawing` The new look for plans and questions in the panel. The main window keeps the plan list and the Decide pill that Saurav picked for it.
- [x] `timer` The timer record, its alarm and its notice.
- [x] `draft` Editing the message before it is sent.
- [x] `own-pages` The agent's own pages in both windows, and a panel that [comes back](../desktop/panel-page-watch.md) when one hangs.
- [x] `keep` [Keep](../../../docs/state/services/gateway/kept-pages.md), which gives a page its own dot in the panel.
- [x] `pull-checks` The [checks of a pull request](../../../docs/state/services/desktop/chat/watch-a-pull-requests-checks-in-its-card.md).
- [x] `number` One number as a card, and the plan card that turns into it.
- [x] `more-views` Weather and a flight, with a [moving picture](../../../docs/state/services/desktop/chat/draw-the-moving-picture-behind-a-card.md) behind each.
- [x] `person` Who a message goes to, from the person's own Contacts.

## Adversarial review

- An independent review of the first plan found that "pick one" and "steps"
  would have been second owners of a question and a plan. Both now use the
  existing owner.
- Writing the model showed that an answered view must open again under a new
  version. Under the same version, a second click held up on the way counts as
  a new answer.
- A press was first planned as its own command. It is a message with one more
  field instead: the chat's queue already owns order, retries and receipts, so
  a second command would have been a second owner of all three.
- A press looked like typing to the panel, which then turned down a waiting
  permission for any message. A press never answers or interrupts anything else.
- An away chat tells a card in words when it is new or changed. The far view
  carries at most eight changed cards, so an old one that was left out may be
  told once more. That is accepted.
- Pause at the exact end of a timer is refused, so a paused timer always has
  time left and the ring is never lost.
- A timer that rang while the app was closed still gives its notice when the
  app opens, for an hour. After that only the card says it ended.
- The agent could have named the version of its page. The gateway
  takes the newest instead and writes it down, so a page that changes later
  changes no card.
- A page linked to this chat but made in another one is not held by this chat, so
  both windows read it by its artifact.
- A page keeps nothing once its card closes. It starts afresh when opened again.
- The list was first planned with a revision, because the answer to a call also
  carried it. The panel now learns it from one ordered follow only, so nothing can
  overtake and there is no revision to keep alive after the last page goes.
- A page that hung was remembered by its card, so its dot could have hung the panel
  again. It is remembered by its bytes.
- Keep is offered in the panel only. The panel belongs to one computer's gateway,
  while a chat in the main window can be on another, and its dot would never show.
- A kept page was first planned to come back after a hang. The panel shows the chat
  instead, so a page that hangs cannot hang it twice in a row.
- The main window draws artifacts and apps in the same frame today and is not
  watched, so a page that hangs there stops that window, as an app does.
