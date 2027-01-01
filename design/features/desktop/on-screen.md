# Nessa on your screen

## User intent

A person holds two keys in any app and asks for help with what is in front of
them. Nessa answers right there: its pointer goes to the spot it means, a small
card beside it says one thing or offers a few choices, and it can type into the
field the person was in. Command+Z takes the typing back. The cards look the
same every time, leave the keyboard where it is until the person writes on one,
leave by themselves, and can always be closed. Asked from the open panel,
Nessa can look at the screen and point at it too, but not type or click.

Sources:

- Agreed with Saurav on 2026-12-30: the
  [mock](https://claude.ai/artifact/4PEW7Q3qro5GcQEihRpxbp), page 2, and the
  [findings](https://claude.ai/artifact/5kKmx6irHfLfNQwjfWrdPg).
- [Hold two keys to ask](hold-to-ask.md): the keys, the picture and the one chat.
- State pages: [type into the field an ask was made from](../../../docs/state/services/host/type-where-asked.md)
  and [show a card beside the spot it is about](../../../docs/state/services/host/card-on-the-screen.md).

What he asked for, in his words:

- "mostly what I want is it being able to type on the active keyboard input [...]
  it should be able to read what's there and you know like change that stuff,
  and maybe I can accept it or not accept it, but command Z would just go there."
- "If I am on like input box and I want Nessa [...] to help me with suggestions
  on what to type, then it can just type it there."
- "It doesn't have to create every single time these components and text, so we
  can make sure that the buttons are aligned [...] each component should
  automatically come with a cross when we hover towards that component."

On 2026-12-31 he asked from the open panel for something on his screen, and
Nessa answered in words alone. Asked whether it may point then too, he chose
"Yes, drawing from the panel too": a fresh picture when Nessa needs to point,
typing and clicking still only with the keys held, and the agent told with each
message what it can use. Tools are to be ones an agent picks "out of its own
will", so nothing tells it what not to use.

On 2027-01-01 he tried it and asked for more: to see the drawing while the model
makes it, in a language that shows line by line and not in JSON that is only
there once it is complete; no list of steps for something this small; the pointer
to go where the drawing is; and drawings right on the screen, not in a card at the side.
He said "Sure" to the [mock](https://claude.ai/artifact/L2bFiATW5bPcYqUujaUs4C)
with its picks. What still comes from it is the size of the words on a card.

The goal is help in place, with nothing to copy and nothing to set up. The two
keys, the pointer and the cards are the ways he picked for it.

## Observations and assumptions

- macOS only, like holding the keys.
- Reading and typing in another app needs the Accessibility permission, which
  belongs to Nessa. The field is found when the hold begins, so allowing
  it helps from the next hold on. The agent says so.
- An app decides what it tells others about its fields. Apps made with Electron,
  such as Slack and VS Code, tell it once an outside tool turns that on. Nessa
  turns it on when the keys go down and looks again until they are let go. A
  field found late counts only if no other app, key or click came in between.
  Some places, such as Google Docs, tell nothing.
- Typing is a paste, which borrows the clipboard. Putting words in through
  Accessibility needs none, but nothing says that every app can undo that.
- macOS may ask the person before an app reads the clipboard. It asks once an
  app tries, and lists it in its settings only then. So Nessa simply reads it on
  the first request to type. If the person allows it in time, the words are
  typed; otherwise nothing is, and the agent says what to allow.
- A terminal takes a line break in pasted text as Return only when its shell
  doesn't mark pastes. Nessa knows a terminal by its app, or by how the field
  names itself, as the one in VS Code does. A shell that hides in a web page
  under another name is not found.
- macOS marks password fields, and says when any app reads secret input.
- Clicking a window of another app brings that app to the front, unless the
  window is a panel that doesn't activate. The card is made one. If that can't
  be done, the card shows but takes no clicks, so it still can't take the
  keyboard. It leaves by itself, and a question is answered in the panel.
- A page in a window without the keyboard isn't told where the mouse is. The
  host looks, and tells it.
- The agent points in the newest picture of the screen it has: the one sent with
  the ask, or one it took since. What moved on the screen since
  then is not followed, so a pointer may be off after scrolling.
- The front app is another one than Nessa Panel while the panel is typed in,
  since the panel doesn't activate. If Nessa Panel is in front after all, the app
  that owns the menu bar counts. That app may show no window at all, so its name
  is told to the agent and nothing hangs on it.
- A picture the agent takes shows the screen as the person sees it, Nessa Panel
  included, so the agent knows what the panel covers. The one sent with a hold
  leaves Nessa Panel's windows out.
- Taking a picture needs the Screen Recording permission, which belongs to Nessa
  Panel. Without it the agent hears so, and answers in words.
- What is in a field or on the screen may be written by someone else, and may
  try to give the agent orders. What limits it: one field, one turn, no Return,
  no control characters, and Command+Z.
- The checks in a browser use a made-up host. The other apps, the permission,
  Command+Z and the pointer are checked by hand on a Mac.

## Out of scope, decided

- While it types, Nessa never presses Return or Send. A click is a request of
  its own, with the rules below.
- More than one click for one ask. After a click the agent has no new picture, so
  a second one would be blind. It says what to click next instead.
- Double clicks, right clicks, dragging, menus and clicks where no name can be read.
- Nessa does not type where it can't read, since it could not tell which field
  it is in. It gives the words in the chat instead, and later on the card with
  Copy.
- Sliders that control an app.
- Reading a field, typing and clicking in a turn started by anything but a hold.
- Looking and pointing in a turn started by anything but a hold or a message
  written in the panel: a message from the main window or a phone, another agent,
  a schedule, or a resumed turn.
- Pictures that nobody asked for. A message from the panel sends none by itself;
  one is taken when the agent looks.

## Reused, not added

- A question beside the pointer is `ask_owner`, with its one record. The card
  is another place it shows and can be answered. The agent ends its turn after
  asking, and the answer is the person's next message. So the panel keeps the
  field, and an answer picked on the card carries it on to the turn that
  message starts.
- The gateway asks a window for something and waits for its answer today, in
  `window.asked` and `window.answer`. The field goes the same way, with the
  turn in place of the window's id.
- The ask's own message carries the offer of its field, as a press on a view
  is carried. So only the connection that sent a turn can offer a field for
  it, and a message that is refused offers nothing.
- The Accessibility check is the one `permission_grant` has.
- A picture the agent takes is uploaded like the one of an ask, into the same
  chat, and read by the gateway from there.
- Cards are drawn with Nessa UI's MiniView.

## How far a turn reaches

A message that offers the screen says how far: `all` for a hold, `point` for one
written in the panel. The agent is told in one line, just before the person's
words, what it can use in this turn. It is asked for when the turn is given to the
agent, so a turn that waited is told what is true then, and it is not saved.

- With `point` the agent can look at the screen and show a card. With `all` it
  can also read the field, type and click.
- Looking takes a picture of the screen the pointer was on when the message was
  sent, as a hold does. The agent gets it with how to count spots in it.
- A turn from the panel, or from a hold that brought no picture, has none at first, so a card with a spot or marks is
  refused with `look_first` until one was taken. A line alone, a drawing and a
  station sign need none.
- Marks and the pointer show while what is under them is what the newest picture showed.
- With every picture it takes, the agent hears which part of it is safe: the
  largest rectangle that Nessa's panel, the menu bar and the Dock leave free. It
  is the largest of the four sides of the panel, or all that is free when the
  panel is not on that screen.
- With every message that offers the screen, the agent also hears what is on it:
  the card as it shows when the person asks, with its pointer, its marks, the
  step of its drawing and the guess. Its line is cut to 280 characters. A hold
  takes the card away as always, and this is noted right before. Spots on
  another screen than the one the message is about are left out. A message
  without a screen says nothing of it, and neither does one sent while no card
  shows.
- The gateway takes every picture it is told of: it reads it once and lets go of
  it, also when the turn ended or the agent stopped waiting meanwhile. The chat
  keeps that the agent looked. The agent's own history has the picture.
- If the message can't be sent, or there is no app to look at, it goes without the
  screen, and the person notices nothing.

## Written in the answer

An agent hands over what a tool is called with only once all of it is written. Its
answer arrives word by word. So what shows while it is written is part of the
answer: a fenced block named `screen`, in which one line is one thing.

```text
say A small house.
line blue 300,500 400,400 500,500
box brown 320,500 480,600 | Home
point 400,620
```

- `say` puts words on the card, up to 400 characters. More is cut, and the agent hears so. It shows word by word; every other
  line shows once it is complete.
- `point` moves the pointer, and the card follows.
- `line` goes through 2 to 40 spots. `box`, `circle`, `underline`, `arrow` and `bracket`
  have two. Each may name one of the eight colors, and have a label after a `|`.
- `choice` is one of up to five answers, with what it means after a `|`. Pressed
  once the turn is over, its words are the person's next message.
- `sign`, `stop` and `from` make a station sign of up to four rows.
- `text larger`, `text smaller` or a size from 13 to 28 changes how large the words on
  cards are, from then on. It draws nothing itself.
- Spots are those of the newest picture, 0 to 1000 each way. The block has no number
  of its own for the picture: a line shows by the one that is there as it arrives.
- A line that can't be read, or is one too many, is skipped, and so is a spot
  without a picture. The rest shows. With the next message the agent hears
  which lines did not show, five at most.
- At most 120 strokes. Nothing else is different from marks: they are left out on Nessa's panel,
  and leave when what is under them changes.
- The agent hears of this way with every message that offers the screen. `show_card`
  stays for what has steps, a guess, words to copy or an own answer. What types,
  clicks or decides who may do what stays a tool.
- The chat keeps the block as the agent wrote it, and shows a small picture of it
  in its place, in the panel and in the main window. Nessa on the phone still shows the lines.

The pointer on the card's page is Nessa's own. It comes from where the person's mouse is,
goes along a slight arc to where a line begins, and the line appears behind it, one
after the other. With more lines waiting it is quicker. Once nothing is left to draw it goes to
the spot of `point`, or leaves. The person's own mouse is never moved. With reduced motion
everything is there at once. The card stays where it is while lines arrive, and moves only when
one would lie under it or the spot is another one.

## One card for everything

The agent fills in a card and never lays one out. The card is one component
with fixed places: a line of text, one body, and a cross. Its bodies are
ready-made too: words to copy, choices, a drawing, a guess, a station sign, an
answer to say or type, and a yes or no to a click. The host puts the card on the screen. So spacing,
buttons, closing and leaving are done once.

- The words are 14 points. The person can have 13, 14, 16, 19, 23 or 28: with "Aa",
  which shows under the cross while the mouse is on the card, with the slider in
  Settings under Appearance, or by asking. It is one setting for all cards. Everything
  on a card grows with its words, and so do the labels of marks; Nessa's pointer and the lines stay
  as they are. A card too tall or too wide for the screen takes the largest size that fits, for that card only,
  and the next press of "Aa" on it starts over at the smallest.
- A pressed "Aa" stays where it was pressed, also when the card grows, shrinks or moves, and
  over the words if it must. It goes back to its place once the mouse is 16 points away. Until then
  the mouse counts as on the card, so that no press lands in the app under it.
- A card that shows in Nessa Panel takes a change from Settings at once: Nessa tells
  the panel, as it does for the keys to ask, and the panel reads the setting again.
- A line is up to 280 characters. It may point at a spot, and it may carry
  words to copy, for when Nessa can't type. Its line breaks become spaces, so
  that the card always fits the screen. For the same reason, what a choice means
  is cut to two lines. The panel has all of it.
- Choices short enough to stand side by side are one track. Longer ones are a
  list, with what each means under it.
- A line stays for four seconds and 60 ms more for each character, at most
  twenty. With words to copy it stays for twenty. A question stays for a
  minute, since its text waits in the panel anyway, and so does a station sign. The time starts again when
  the mouse leaves the card.
- A question of who may use what, and one where a folder has to be picked, stay
  in the panel only.

### Marks and drawings

Both come with a line of text, in the same `show_card`, and leave with it. So
closing, time and the newest card winning need no second set of rules. A card
has marks or a drawing, not both: one is about the screen, the other stands on
its own. A card with either stays for twenty
  seconds, whatever its text, or for a minute while it asks for a guess.

**Marks** are drawn over the app the ask was about.

- From `show_card` at most five: a circle, a box, an underline, an arrow or a bracket. Each goes
  `from` one corner `to` another in the picture, 0 to 1000 each way, like the
  spot. An arrow points at `to`, and its
  two ends differ. An underline runs along the bottom. A bracket
  stands on the right side and opens to the left. A circle, a box and a bracket
  need a height, and all but an arrow and a bracket need a width.
- A mark may have a label of up to 24 characters. It goes under an underline and
  to the right of the others, and to the other side at an edge of the screen.
  The card's page measures the labels with the card, and the host places both.
- From `show_card` a mark has no color of its own. The agent never gives the width of a line.
- The mouse goes through marks. Only the card takes clicks.
- Nothing is drawn on Nessa's own panel. If the line of a mark, or the tip of the
  pointer, would lie on it, only the line of text shows, and the agent hears
  that. A box or a circle around the whole panel is fine, since its line is
  beside it. When the panel is dragged onto a mark, a label or the pointer later, they leave. What
  lies under the panel can't be pointed at, so the agent says where it is. The
  card and the labels are put beside the panel; a label with no room there is
  left out.
- The pointer follows the rules of the marks, and it turns away from the panel
  when they are side by side. When it leaves, its card stays where it is, and it
  doesn't come back with a question. A question also doesn't point at a spot from
  an older picture.
- A mark takes up the rectangle of its corners and its label. The host tries a
  fixed list of places for the card, beside the spot and beside each mark, and
  takes the first that covers neither the spot nor a mark. If there is none, as
  with a box around the whole window, it takes the one that covers the least of
  the marks. The spot is never covered.
- A mark belongs to what is under it: the topmost window there, floating ones
  included, the menu bar with its app, or the desktop. Open menus, notices and whatever else macOS
  keeps above the Dock are not looked at. An arrow is about its tip, a drawn line about every spot it goes through, any other mark about its middle.
  Marks show only while each of them has the same thing under it as in the picture,
  a window in the same place and size. An app that comes to the front and covers
  no mark changes nothing. If one of them has something else under it when they arrive, only the line
  shows, and the agent hears that the marks don't. If that happens later, the host
  tells the panel's page, whose model drops the marks, and they don't come back
  for that card. If the screen the ask
  was made on is gone, they are left out, like the pointer.
- The mock had marks leave when the page moves. No app says that it scrolled, so
  a mark may be off after scrolling. The person closes the card or speaks again.

**A drawing** is a body of the card, 16 by 9, on a grid of 1600 by 900.

- It has at most 40 parts, drawn in the order given, later ones on top. A part is
  a line, an arrow, a box, a circle, a shape of 3 to 24 points, or a word. It has
  a name, used once, one of eight colors, and whether it is filled. The colors
  are ink, gray, white, blue, green, yellow, red and brown. Names and words have
  up to 24 characters.
- It has one to eight steps. A step is one line of text of up to 140 characters
  and says where everything is: which parts are hidden, how far parts stand from
  where they were given, and which boxes have another height, measured from their
  bottom, so that water can rise. One move may name several parts,
  but a step moves a part at most once and gives it at most one height. A part a step
  does not name is visible and where it was given. So going back is exact. The
  tool's description says this and shows two steps.
- A part must begin inside the grid. What a step moves past the edge is cut off
  there, so a gate can slide out at the top. For a word only its start is
  checked.
- The first step's line is the card's `text`, then up to 140 characters too, and
  the later steps bring their own. A drawing takes no words to copy.
- The card of a drawing has one width, 420, and keeps room for its longest line,
  so Back and Next never move under the mouse.
- Next shows the next step. On the last it reads "See it again" and shows the
  first. Back stops at the first. There is no playing by itself: the person sets
  the pace. With reduced motion, parts appear and move at once.
- A drawing with something wrong is refused whole, and the agent is told which
  step and part. Nothing is half drawn.

### A guess before the answer

A drawing may ask for a guess first. It is a line across the drawing that the
person drags to where they think something ends up.

- `drawing.guess` is `{way, answer, within, right, low, high}`. `way` is
  `height` (a level line, dragged up and down) or `across` (an upright line,
  dragged sideways). `answer` is where the line belongs, as the same y or x
  that `points` use, so 0 is the top or the left. `within` is how near counts as
  right, 1 to 200. `right`, `low` and `high` are
  what the card says after the guess, up to 140 characters each. Low is below
  the answer (a larger y), or left of it. An answer whose `within` reaches the
  middle, where the line starts, is refused, since doing nothing would be right.
- The first step's line asks the question and must not show the answer. A
  drawing with a guess has at least two steps. The second step takes no text:
  its line is `right`, `low` or `high`.
- The line starts in the middle of the drawing, and Check can't be pressed
  before it has moved. "Check my guess" takes the place
  of Next on the first step, and Back is not there. Pressing it shows the second
  step. The line stays where it was put, on every later step and when going
  back, but can't be moved any more, and a thin line shows the answer beside it,
  so the person sees how far off they were, and a drawing that doesn't match
  its own answer shows.
- Nothing is sent to the agent. It is judged on the card, from the guess and the
  answer alone.
- Until the guess is made the card stays for a minute. After that it is a
  drawing like any other.
- While a press that began on the card is held, the mouse counts as on the card,
  also when it slips off. It ends when the button is let go, or with the card or
  its page. A press that began in another
  app doesn't count, unless the mouse was on the card within 40 ms before it.

### An answer in the person's own words

A line may ask for an answer: `reply: {tried?}`. It takes no drawing, marks or
words to copy with it, and the agent ends its turn after it.

- The card shows the line, a field for up to 1000 characters, "Hold ⌃⌥ to say
  it" with the keys the person chose (nothing if holding is off), and Check.
  With `tried`, which the agent sets once the person has had a try, there is
  also "Show me".
- Check and "Show me" send the words as the person's next message, in the chat
  of the turn that asked, and carry the field on to the turn it starts, as an
  answer to a question does. They wait their turn, never join a running one, and
  leave the chat's waiting questions alone. The agent then gives a hint or says
  that it is right.
- Saying it is an ordinary ask with the keys, which takes the place of the card.
  The time stands still while they are held. The agent has the chat, so it knows
  what was asked.
- The field opens when the turn has finished, and its minute starts then. Until
  then it is there and takes no words, for ten minutes at most.
- `window.screenEnded` also comes when the screen is only taken away from a turn
  that goes on. It says so with `isTaken`. The line then stays without its
  field to write in, and the field of the app is let go. If the turn ends with a
  question of `ask_owner` instead, the line becomes a plain one too, and the
  question comes after it. One thing is asked at a time.
- It is not an owner ask: nothing waits for it, and it doesn't show under
  Decisions. If the card leaves, nothing is left over.
- When the gateway has taken a newer message of the person's in that chat, the
  card leaves. Words that join the running turn don't count, and neither does the
  reply itself.
- The reply never falls back to the chat for asks. If its chat was deleted or the
  field is no longer kept, nothing is sent and the card leaves.

**The keyboard.** A card doesn't take it, but for this field.

- A press in the open field asks the host by the card's number. The host checks
  that this card has an open reply and only then lets its window take the
  keyboard. Check, the cross and the rest of the card never do. The other app stays
  in front.
- The card gives it back when the words are sent, when it closes, is replaced or
  taken down, when its page reloads, or when the person clicks elsewhere.
- Escape closes the card. Return sends, but not while letters are being composed,
  as in Japanese. Shift+Return is a line break.
- macOS gives the keyboard back once the window leaves the screen. So the host
  takes a card that should still show off the screen and puts it back at once.
- While the card has the keyboard, `type_text` is refused with `other_field`,
  since Command+V would land in the card. It is checked right before the paste.
- Ten minutes after it got the keyboard the card closes, so one left alone leaves
  too.
- Words that can't be sent stay in the field, and the card says so. They live in
  the card's page only, so a reload of that page loses them.

### A station sign

For a train, a bus or a ferry a line may bring `trips: {title, rows, source}`. It
takes no words to copy, marks, drawing or reply with it. Saurav asked for "the
actual train sign colors".

- The card shows a black sign like New York's, with a title of up to 40
  characters and one to four rows. Everything wraps and nothing is cut.
- A row is `{line, color, letters?, text, time?, note?}`: the line's name, up to 5
  characters, on a bullet in the line's own color, then up to 32 characters of
  text, and a time and a note of up to 8 each.
- `color` and `letters` are what the city publishes, in the open timetable data
  most cities have (GTFS `route_color` and `route_text_color`). `letters` is
  `white` or `black`, and white when the agent doesn't know. The card keeps it as
  long as it can be told from the color (a contrast of 2, since New York's own
  white on orange is under 3), and otherwise takes the other one.
- A line as dark as the sign gets a thin light ring.
- The sign looks official, but the agent fills it in, and a page it read may be
  wrong. So the card always says "Found by Nessa on" and the `source`. The tool
  asks for the word timetable unless the times are live, for the day unless it is
  today, and for a plain line when nothing can be looked up.
- It stays for a minute, and nothing on it can be pressed but the cross.
- The mock also showed the pages while the agent reads them, and a drawing of the
  way. Neither is built.

### A click for the person

The agent may click one button, link or tab in the app the ask was about. Saurav
decided on 2026-12-30: only clicks that the ask is about, everyday ones simply
happen, one the agent isn't sure about counts down first, and anything that sends,
buys, deletes or changes something waits for a yes with no countdown. Every click
gives its reason.

- `click` is `{at, name, reason, kind}`: the spot in the picture, the words on the
  thing, up to 80 characters, one sentence of up to 140 that says why, and `asked`,
  `unsure` or `changes`.
- The host looks at what is at that spot. Its name must be the one the agent gave,
  apart from capitals, spaces and punctuation. Otherwise nothing is clicked, and
  the agent hears the real name, marked as text from another app.
- The host may take a click for more than the agent said, never for less. A button
  or a short link with a word such as Send, Buy, Reply, Sign in or Save on it
  `changes` things, and so does everything in a dialog, a window's own buttons and
  System Settings. A tab is exempt, since it only leads somewhere. In a link of more
  than four words only the first word counts: "How to delete your account" is a
  story, "Delete my account and all data" is not. The words are English,
  so in another language it rests on what the agent says. That is written down
  because it is the weak spot.
- Once the agent called a click of an ask `unsure` or `changes`, no later one of
  that ask counts as less, also when the first was refused. So asking again under a nicer name gains nothing.
- `asked` is clicked at once, with no card.
- `unsure` shows the card: "Click “Next” in Mail?", the agent's reason, and "Click
  in 6". After six seconds it is clicked. Tab clicks now, Escape stops it, and so
  do the two buttons. The countdown stands still while the mouse is on the card or
  keys are held.
- `changes` shows the same card with no countdown. It waits for Tab, Escape or a
  button, 45 seconds at most, and then nothing is clicked.
- No click is made later than 50 seconds after the agent asked, also when the app was
  slow to say what is there. The gateway gives up after 55.
- The name on the card is the one the host read, not the agent's. A name of more than
  80 characters is cut with "…" there, but it is judged and compared by all of its
  words. If it changes something, the person couldn't see what they agree to, so
  nothing is clicked.
- Tab and Escape are Nessa's from when the card has shown for a second in which
  nothing was pressed until the click is made or called off. So a Tab meant for the app is
  not taken for a yes. In that second Click is dim, and its words don't move when
  the keys come. If Nessa can't have both keys, the card says nothing about
  them and nothing counts down, since there is no quick way to stop it.
- Any other key, or a click elsewhere, stops it. The person is doing something.
- Right before it clicks, the host reads the thing again. If its name, its window
  or its place changed, another app is in front, keys are held or the turn is over,
  nothing is clicked.
- One ask gets one click. After a click, a stop, or one that isn't sure, there is no
  other. A refusal for any other reason leaves room to try again.
- The agent's call stays open until it is decided, so it hears one answer: what was
  clicked and who decided, or why not. It never hears what the click did.

## Who owns what

| Fact | Owner |
| --- | --- |
| Which field and which screen an ask is about, and its latest reading | The host, by the turn's id |
| Which connection a running turn may ask | The gateway, from the message that started the turn until it ends |
| What is in the field | The other app, read again before each use |
| How far a turn reaches | The panel says it with the message. The gateway keeps it with the turn |
| Whether an agent may read, type or click | Cedar, `screen.use` |
| Whether an agent may look or point | Cedar, `screen.point` |
| What the agent is told it can use | The gateway, from the same offer Cedar is asked about, when the turn is given |
| Whether a turn has a picture to point in | The panel's page, by the turn's id |
| Which windows the newest picture shows, and where | The host, by the turn's id, as they were just before and just after the agent took it, or once as a hold began |
| A picture the agent took | The gateway, from when the panel tells it of the upload until it is let go of |
| A question and its answer | The gateway's owner ask |
| What the card shows now, how long, and whether it was closed | The panel's page, one pure model |
| Where the mouse was when the keys were held | The host, kept with the ask, and then the panel's page with the turn |
| Where the card is, and whether the mouse is on it | The host |
| Which step of a drawing shows | The same model, with the card |
| The guess, and what is said about it | The card's page while it is dragged, then the same model, with the card |
| Whether a reply is open, on its way or failed | The same model, with the card |
| The words being written | The card's page, until they are sent |
| Whether the card has the keyboard | The host. The model only hears that the card is being used |
| Which chat a reply goes to | The panel, kept with the turn when its ask is sent, and carried with the field |
| What a written line means, and how much fits | One reader of the language, used for the card and for the chat's picture |
| Whether an answer with lines belongs to a turn that may point | The panel's page, by the turn's id, as for `show_card` |
| How far the pen is | The card's page. What was drawn stays drawn when more arrives |
| What is at a spot and what it is called | The other app, read by the host twice: when asked and right before the click |
| What kind of click it is | The host, never less than what the agent said for this ask |
| Whether a click was decided, by whom, and the countdown | The host. The card only shows it |
| Which letters a line on the sign gets, and its ring | The card's page, from the color |
| How many parts, rows, steps and letters | The protocol's schema, which the tool is checked against |
| Whether a step names a part there is | The tool, before anything is sent |
| Which windows are on the screen now | macOS, asked by the host while marks show. Of Nessa Panel's own only the panel counts, and only when the picture shows it |
| How large the card is | The card's page, which measures it |
| Which part of a picture is safe | The host, from the panel in the newest picture it took |
| What the agent hears was on the screen when the person asked | The model of the card, read as the message is sent |
| The clipboard | The person |

## Contract

- A message may carry `screen: {app, reach, shown?}`: the name of the app it was asked from,
  `all` or `point`, the card that showed: `{text, body?, at?, marks?, step?, guess?}`, and the written lines that did not (`missed`). It is about this moment and is not saved.
- `window.screenAsked {commandId, turnId, action}` goes to that connection
  only. The action is `read`, `look`, `type {text, reading, replace?}`,
  `click {at, name, reason, clickKind}`, or `show {text, at?, copy?, marks?, drawing?, trips?, reply?}`. `at` is a spot in the picture, 0 to 1000 each way.
- `window.answerScreen {requestId, commandId, answer}` answers it with the field, with
  `shown`, with `clicked`, with `looked` and the kept picture's digest, type and size,
  at most 2,000,000 bytes of JPEG, and its safe part, or with why not. An answer to a click carries what was found
  there: its name, its kind and who set it off.
- `window.screenEnded {turnId, askId?, isTaken?}` says that the turn is over and which question it asked, or that
  the turn goes on without the screen.
- `read_field` gives the text, the selection, whether it has several lines, and
  the reading's number, marked as text from outside. A long text is cut to 8 KiB around the caret and says so.
- `type_text` puts words at the caret or over the selection. With `replace` it
  puts them over that exact text, which must be there once.
- `look_at_screen` gives the picture, marked as from outside, and its safe part.
- `show_card` shows a line, with its spot and its words to copy.
- `click` clicks one thing, once it was decided. Its call waits for up to 55 seconds.
- Every step takes time in line with the length of the text. One request runs at a time on the whole Mac, since there is one clipboard, and
  at most four wait.

## Where the words go

The chat keeps what the agent read and typed, like every other tool it uses,
and whoever the chat is shared with can see it. A picture the agent took is not shown in the chat. The use record, the logs and
the telemetry hold the app's name, the length and the outcome, never the text. A
click is the exception: its use record also keeps the agent's name for the thing, its
reason and its kind, and the name, the kind and who decided as the host found them,
so that the owner can see later why something was clicked.

## Orderings

| What happens | While | Then |
| --- | --- | --- |
| The agent types | the text, the selection or the field changed, or keys are held | Nothing is typed, and the agent is told why |
| The agent types | it has not read the field in this turn | Refused, and told to read first |
| The words don't show for ten seconds after the paste | in this turn or a later one | Unsure, and nothing more is typed in that app while it may still paste. The agent gives the words in the chat |
| The person typed a letter just before the paste | the app has not taken the paste yet | Nessa's words stay on the clipboard until they show |
| The app doesn't select the text to replace | the agent replaces it | Refused, and the earlier selection comes back |
| macOS wants to ask about the clipboard | the agent types for the first time | macOS asks. Allowed within four seconds, the words are typed. Otherwise nothing is, and the agent says what to allow |
| An answer is lost | the words may be typed | The agent hears that it isn't sure, and must read before it types again |
| The connection drops, or the panel's page reloads | the turn goes on | The turn has no field from then on |
| Nessa Panel quits | a turn runs | The turn goes on without the screen |
| Somebody other than the owner, or another agent, writes into the running turn | the turn goes on | No turn of that chat has a field from then on, one still waiting included, since the words may join that one instead |
| The agent points at a spot | the turn has no picture yet | Refused with `look_first`, and it can look and point again |
| The agent looks | an earlier picture is there | From then on only the new one counts. If it fails, the agent has to look again before it points |
| The agent looks | an earlier look of the same turn is on its way | Refused as busy |
| A window opens, closes or moves | the picture is being taken | The picture counts. A mark on a spot that changed meanwhile is left out, and the agent hears so |
| The agent looks | the picture can't be taken, kept and read in 20 seconds | It hears so and answers in words. A picture that comes too late is let go of all the same, and gives the agent nothing to point in |
| The connection drops | a picture is being uploaded | The gateway is never told of it, so what arrived stays with the chat's files until the chat is deleted, as any upload that was never sent |
| The gateway lets go of a picture | that fails, or can't be recorded | The look counts as failed, and the picture stays with the chat's files until the chat is deleted |
| Another app comes to the front | between the look and the card | Marks it does not cover show. If it covers one, only the line shows, and the agent hears so |
| A message is written in the panel | a turn runs, and it joins that turn | That turn keeps what it was offered |
| A message from the panel is refused, or written into a chat that belongs to someone else | | Its offer is let go |
| An ask can't be sent | | Its field is let go. Sent later by hand, it is an ordinary message |
| The person is asked to allow Accessibility | a turn runs | The agent says to hold the keys again afterwards |
| The app doesn't answer | the field is read | Nessa stops waiting after one second and says it can't read there |
| The person closes the card | a question waits in it | The question keeps waiting in the panel |
| The person closes the card | the turn goes on | It stays closed until the agent shows something new |
| The person closes the card | a newer one has just taken its place | The newer one stays |
| Next or Back is pressed | the card holds a drawing | The step shows. The time stays stopped while the mouse is on the card, and is twenty seconds from when it leaves |
| Next or Back is pressed | a newer card has just taken its place | Nothing happens to the newer one |
| Check my guess is pressed | a guess was made, or a newer card took its place | Nothing |
| The mouse slips off the card | it drags the line of a guess | The card stays, and the line stops at the edge of the drawing |
| The card's page reloads | the line was dragged, not checked | The line is back in the middle |
| Words are sent from the card | the turn is not over, or they were sent already | Nothing |
| The turn ends | a reply was closed before that | The field is let go |
| The card is closed or replaced, or a new ask is said | a reply is on its way | It still counts. If it turns out not to be taken, the field is let go |
| The time is up | a reply is on its way | The card stays until it is known |
| A reply can't be sent | the card still shows | The words stay, and can be sent again with the field |
| The turn of an answer or a reply ends | the panel hasn't heard yet whether it was taken | The field waits for that. Not taken, it goes back to the card; taken, the end counts then |
| Whether a reply was taken can't be told | | The card leaves, and the field is let go |
| The connection drops | a reply shows | The card leaves |
| Another card is shown | the person writes in this one | The newer card shows, the words are gone, and the keyboard goes back |
| The keys are held | the card has the keyboard | They are heard as always, and the ask is about the app in front |
| The card takes no clicks on this Mac | a reply is shown | Only the line stays once the turn is over |
| Another app comes to the front | marks or the pointer show, or are on their way | They stay unless it covers one. Then only the line shows, and they don't come back, also not after the card's page reloads |
| The panel opens or is dragged | marks or the pointer show | They stay unless it comes onto one. Then the same |
| The agent points at something under the panel | | Only the line shows, and the agent hears `on_panel` |
| The card leaves | the message that tells of it waits its turn | The agent hears of it all the same, and that it may be gone |
| A line arrives | the person closed this card | Nothing. Another block may show again |
| A line arrives | a newer card, or a newer block, has taken its place | Nothing |
| The turn goes on without the screen, since somebody else wrote into it | the agent writes a block | The card leaves if it was half written, and nothing more shows |
| A line arrives | the agent takes another picture | The block goes on in the picture it began in |
| A line arrives | the agent is still taking its first picture | It waits for the picture, as `show_card` does |
| The turn ends | the last lines are still on their way from the answer | They are waited for, two seconds at most |
| The turn is stopped, or the connection drops | a block is half written | Its card leaves |
| What is under the drawing changes | it is being written | The strokes leave and don't come back. The words still show |
| A choice is pressed | the turn is not over | It can't be pressed yet |
| The card's page reloads | lines are being drawn | They are drawn once more |
| The card's page reloads | a drawing shows a later step | The same step shows again |
| Another line is shown | the card holds marks or a drawing | They leave with the card they came with |
| Another line is shown | the card holds a station sign | It leaves with the card it came with |
| The mouse is on the card | its time is up | It stays, and its time starts again when the mouse leaves |
| Copy is pressed on a card | words are being typed | The words to copy are what comes back on the clipboard once the typing is over |
| A choice is pressed | the answer is on its way | The other choices can't be pressed, and the card leaves once it is taken |
| An answer comes to a question that no longer waits | | The card leaves, and the field is let go |
| An answer can't be sent | | The card says so, and the choices can be pressed again |
| A question is answered on the card | its turn is over | The answer's own turn gets the field, if the person is still in it |
| A question is answered in the panel, closed on the card, left for a minute, or passed over by a new ask | | The field is let go |
| A question is answered in the panel | the turn that asked it still runs | The turn's end finds it gone, and lets the field go |
| Whether an answer was taken can't be told | | The card leaves, and the field is let go. The panel shows the message |
| The panel's page reloads | a card shows | The card leaves |
| The agent clicks | another app is in front, or something else is at the spot | Nothing is clicked, and the agent is told why |
| Tab is pressed | the card has shown for less than a second | The app gets it. Nessa doesn't have the key yet |
| Don't, Escape or the cross is pressed | a click waits | Nothing is clicked, and this ask gets no other |
| Another card is shown, the panel's page reloads, or a new ask is said | a click waits | The same |
| The card never shows | a click waits | After five seconds nothing is clicked, and the agent is told |
| The thing moves, changes its name or goes | a click was agreed to | Nothing is clicked |
| The turn ends or is stopped | a click waits | Nothing is clicked |
| An answer is lost | it may have been clicked | The agent hears that it isn't sure, and does not try again |
| The spot is near an edge of the screen | | The card opens to the other side, and the pointer turns with it |
| The screen it was asked on is gone | | The card shows on the main screen, without a pointer |
| A question is answered in the panel | the card shows it | The card leaves |
| Two cards want to show | | The newest shows. A waiting question comes back after a line of text |
| A new ask is said | a card shows | The card leaves. While the keys are only held it stays, so a person can speak about it |
| The turn ends | the card shows a line or the typed-text actions | The card leaves after its time |

## Requirements

- **ONSCREEN-001** [model]: Nessa types only while the field the ask began in has the keyboard, never while keys are held, and never once Nessa Panel has heard that the turn is over.
  Model rules: host-type-where-asked#OnlyTheAskedField, host-type-where-asked#NotOnceTheTurnIsKnownOver, host-type-where-asked#NotWhileKeysAreHeld
- **ONSCREEN-002** [model]: Nessa types only from the latest reading the agent was given, with text and selection unchanged by anyone else, over exactly the text it was asked to replace, and never behind a paste an app may still sit on. So neither a lost answer nor a slow app leads to typing twice.
  Model rules: host-type-where-asked#OnlyFromWhatTheAgentSaw, host-type-where-asked#NotOverWhatThePersonWrote, host-type-where-asked#TypedOnce, host-type-where-asked#NothingBehindAStuckPaste, host-type-where-asked#OnlyOverTheWantedText
- **ONSCREEN-003** [model]: The answer says truly what happened: refused means nothing was typed, typed means it was, and anything else is unsure.
  Model rules: host-type-where-asked#RefusedTypedNothing, host-type-where-asked#TypedIsTrue, host-type-where-asked#TypingCanFinish
- **ONSCREEN-004** [model]: The person's own clipboard comes back after the field shows the words, or after ten seconds. Something they copied meanwhile stays.
  Model rules: host-type-where-asked#OnlyNessasWords, host-type-where-asked#ClipboardComesBack, host-type-where-asked#WhatWasCopiedIsKept
- **ONSCREEN-005** [test]: The host's own steps for typing follow ONSCREEN-001 to 004 for every order of events, checked by walking every state.
- **ONSCREEN-006** [test]: Password fields are never read or typed in, nor is anything while an app reads secret input. Control characters are refused, line breaks are refused in a field of one line and in a terminal, and a line break at the end is left out.
- **ONSCREEN-007** [test]: Only the agent of a turn that the person's own hold started can read the field, type or click, by the `screen.use` policy. Each use and each refusal is recorded with its turn and outcome, without the text that was read or typed.
- **ONSCREEN-008** [test]: The gateway asks only the connection that sent the turn, and forgets it when the turn or the connection ends.
- **ONSCREEN-009**: Asked to write, the agent reads the field and puts the words in it.
  Required scenarios: types-where-asked, tells-when-it-cannot-type
- **ONSCREEN-010** [test]: The agent gives only words, a spot and choices. Every card has the same places and a cross, and the cross closes that card and no other.
- **ONSCREEN-011** [test]: Every card leaves by itself, but not while the mouse is on it, the keys are held, an answer is on its way, or a click waits, which is 45 seconds at most. A question that waits comes back after a line, and still waits in the panel after its card is gone.
- **ONSCREEN-012** [test]: One answer counts once. An answer picked on the card carries the field on to its own turn, and any other end of the question lets the field go.
- **ONSCREEN-013** [test]: The card stays on the screen, never covers the spot it points at, and takes the keyboard only as ONSCREEN-023 says.
- **ONSCREEN-014** [test]: Nessa types with one paste, and besides selecting the text to replace it changes the field in no other way, so one Command+Z takes all of it back.
- **ONSCREEN-015**: The agent's answer shows beside the spot it is about, and a choice made there is carried out in the field the person was in.
  Required scenarios: line-beside-the-spot, pick-then-type
- **ONSCREEN-016** [test]: Marks and drawings leave with their card or before it, however it leaves, and marks show only while each has the same thing under it as in the picture: the same window in the same place, the same app's menu bar, or the desktop. A new card never keeps the marks of the one before.
- **ONSCREEN-017** [test]: A mark is drawn where its corners are in the picture, on the screen the ask was made on and nowhere else, and the mouse goes through it. Of the places the host tries, the card takes one that covers no mark if there is one, and otherwise one that covers the least. It never covers the spot.
- **ONSCREEN-018** [test]: A drawing is taken whole or refused whole, and the refusal names the step and the part. The canal lock of the mock is taken.
- **ONSCREEN-019** [test]: What a step shows depends only on the drawing and the number of the step. A press counts only for the card it was made on, and never starts the time under the mouse.
- **ONSCREEN-020**: Asked to explain, the agent marks what it means on the screen, or draws it one step at a time.
  Required scenarios: marks-on-the-screen, drawing-step-by-step
- **ONSCREEN-021** [test]: No later step shows before the guess is made. A guess counts once, on its own card, stays where it was put, and what the card says about it depends only on the guess and the answer. A guess that is right without moving the line is refused.
  Required scenarios: guess-before-the-answer
- **ONSCREEN-022** [test]: A reply opens only when its turn is over and asked nothing else. It is on its way at most once at a time, into the chat of that turn, with the field of that turn. In every other ending the field is let go exactly once.
- **ONSCREEN-023** [test]: The card has the keyboard only after a press in an open reply, for ten minutes at the most, and gives it back however the card ends. Nessa types nothing while the card has it.
- **ONSCREEN-024**: Asked to teach, the agent asks the person to say it back in their own words, and gives a hint before the answer.
  Required scenarios: say-it-back
- **ONSCREEN-025** [test]: A station sign is taken whole or refused whole, with the row named, and reaches the card as it was given. A line's name can be told from its color and its color from the sign, whatever colors come. It stays a minute.
- **ONSCREEN-026**: A station sign the agent gives shows beside the spot in the lines' own colors, with its times and where they are from.
  Required scenarios: station-sign
- **ONSCREEN-027** [test]: A click is taken for at least what the agent said, and for one that changes things when its name, its dialog or its window says so. The name the agent gave must be the one on the thing.
- **ONSCREEN-028** [model]: One ask gets one click at most. One that changes things needs the person's yes, an unsure one is seen for six seconds first, and none is made after a stop, on something else than was shown, while the person is busy, or once the turn is over.
  Model rules: host-click-when-asked#OneClickAnAsk, host-click-when-asked#ChangesNeedAYes, host-click-when-asked#UnsureIsSeenFirst, host-click-when-asked#NeverLooserThanBefore, host-click-when-asked#NothingAfterAStop, host-click-when-asked#OnlyWhatWasShown, host-click-when-asked#NotWhileThePersonIsBusy, host-click-when-asked#NotOnceItIsOver
- **ONSCREEN-029** [model]: Every click gets one true answer, and Tab and Escape go back to the app however it ends.
  Model rules: host-click-when-asked#AnswerIsTrue, host-click-when-asked#KeysGoBack, host-click-when-asked#EscapeWorksUntilTheClick, host-click-when-asked#EveryClickEnds
- **ONSCREEN-030** [test]: A click without a reason is refused. Its use record keeps the reason, what was found and who decided, and the agent hears the same.
- **ONSCREEN-031** [test]: A plain click shows no card. Any other shows the thing's real name, the agent's reason, and a yes and a no, until it is decided.
  Required scenarios: before-a-click
- **ONSCREEN-032** [test]: A message written in the panel lets its turn look and point, by the `screen.point` policy, and never read, type or click. A message that joins a running turn, and one from a hold, change nothing. Without a screen the message is still sent. The screen is let go of when the message was surely not taken, and kept while that is not known.
- **ONSCREEN-033** [test]: A spot or a mark is refused until the turn has a picture. The gateway's answer that the agent got the picture is what counts, so one that came too late gives nothing to point in, and a card that comes before that answer waits for it. A spot is counted in the newest picture the agent got, and marks belong to the windows in that one.
- **ONSCREEN-034** [test]: The agent is told just before the person's words what this turn can use, as it is when the turn is given, and nothing in a turn that has no screen. It is never saved, and it fits in what a message is measured at.
- **ONSCREEN-035** [test]: A picture the agent took reaches it once, and is then let go of, also when the gateway could not read all of it, the turn ended, or the agent stopped waiting. If it can't be let go of, the agent does not get it and the look is not recorded as done.
- **ONSCREEN-036**: Asked from the open panel where something is, the agent looks and marks it on the screen.
  Required scenarios: marks-from-the-panel, the-agent-gets-the-picture
- **ONSCREEN-037** [test]: The agent is told that its marks show only if they do. When the line shows without them it hears so, and that it can look and point again.
- **ONSCREEN-038** [test]: Neither a mark nor the pointer is ever drawn on Nessa's own panel, and the card and the labels keep off it. With every picture the agent hears the largest part that is free of it, and when something would lie on it, that it does not show. The pointer leaves for the same reasons as a mark. On its way it may pass over the panel.
- **ONSCREEN-039** [test]: With a message that offers the screen the agent hears what its card showed as the person asked: the line, the pointer and the marks that are still there, the step and the guess. A retry says the same, and nothing is told when no card shows.
- **ONSCREEN-040** [test]: What the agent writes for the screen shows line by line while it writes. A line that can't be read or shown takes nothing else with it, and the agent hears of it with the next message.
- **ONSCREEN-041** [test]: Written lines show only for a turn this panel offered its screen to, and draw or point only in a picture. A card the person closed doesn't come back with the next line, and one that was cut off leaves.
- **ONSCREEN-042** [test]: While lines arrive the card stays where it is unless one would lie under it or the spot is another one. The pointer comes from the mouse, draws each stroke once and in order, and leaves. The person's own mouse is not moved.
- **ONSCREEN-043** [test]: The chat shows a small picture of what was written for the screen, with its words, and never the lines.
- **ONSCREEN-044**: Asked for a drawing, the agent draws it on the screen while it writes.
  Required scenarios: drawn-while-written
- **ONSCREEN-045** [test]: A written choice counts once, only after its turn is over, and is the person's next message with the field of that turn.
- **ONSCREEN-046** [test]: The words on a card have the one size the person chose, 14 points until then, and a card that shows takes a new size at once. It is kept where Nessa and Nessa Panel both read it.
- **ONSCREEN-047** [test]: Each press on "Aa" is one size up, and after the largest it starts over. The button stays under the mouse while it is pressed again.
- **ONSCREEN-048** [test]: Asked for larger or smaller words, the agent changes them with one written line, one in each block. It counts once, and the agent hears if it failed.
- **ONSCREEN-049**: The person changes how large the words on a card are on the card, in Settings, or by asking.
  Required scenarios: text-size

## Plan

Each step is one pull request. A rule whose step is not built yet is moved into
that step's pull request, so that no rule is on main without its check.

- [ ] `typing` ONSCREEN-001 to 009 and 014. Before it counts as done, it is
  tried on a Mac in Mail, Notes, Messages, Slack, Chrome and VS Code: read,
  type, replace, type a link and two paragraphs, one Command+Z, holding the keys again right after typing, and
  typing for the first time on a fresh install.
- [ ] `card` ONSCREEN-010 to 013 and 015: the pointer, the card with its cross
  and its time, a line of text, words to copy, and choices. Before it counts as
  done, it is tried on a Mac: a click on the card leaves the keyboard in the
  other app, also beside a full-screen app and on a second screen. An Undo
  button is left out, since Command+Z does it.
- [ ] `drawing` ONSCREEN-016 to 020: marks on the screen and the drawing body.
  Before it counts as done, it is tried on a Mac: marks land where they should
  on a Retina and an outside screen, and the app under them still takes clicks,
  also right after the mouse leaves the card quickly.
- [ ] `guess` ONSCREEN-021: a guess before the answer. Before it counts as done,
  the drag is tried on a Mac, also with the mouse slipping off the card.
- [ ] `reply` ONSCREEN-022 to 024: an answer to say or type in one's own words.
  Before it counts as done, it is tried on a Mac: the keyboard comes back to the
  field in Mail, Slack and Chrome, a full-screen app stays, and with Nessa's own
  panel open the keyboard doesn't go to its composer.
- [ ] `trips` ONSCREEN-025 and 026: the station sign. Before it counts as done, an
  agent is asked for a real trip in two cities, by hand: it looks the times and
  the colors up, and says so when it can't.
- [ ] `click` ONSCREEN-027 to 031: click a button, a link or a tab for the person.
  Before it counts as done, it is tried on a Mac in Mail, Safari, Chrome and Slack: a
  link is clicked at once, Tab and Escape answer a card and then work in the app
  again, Send waits, and a dialog that opens during the countdown stops it.
- [ ] `panel` ONSCREEN-032 to 039: looking and pointing for a message written in
  the panel. Before it counts as done, it is tried on a Mac: with the panel open
  over another app, the mark lands on the right thing, the agent's picture shows
  the panel, a mark stays when another app comes to the front without covering it,
  also a floating window's, a mark leaves when the panel is dragged onto it, the
  next message knows what is still on the screen, and a turn without Screen Recording says what to allow.
- [ ] `writing` ONSCREEN-040 to 045: lines in the answer that show while they are
  written. Before it counts as done, it is tried on a Mac with Codex and with Claude: the
  first line shows before the answer is finished, the pen starts at the mouse, a
  drawing lands where the picture had it, and a small request brings no list of steps.

- [ ] `text size` ONSCREEN-046 to 049: one setting and three ways to change it. Before it
  counts as done, "Aa" is pressed through all sizes on a Mac, with a card on either side of its spot.

## Adversarial review

An independent review of the first plan said no. What it changed:

- A stopped or slow request could type after the agent had been told it was
  unsure, and the agent would then type again. Every request now names the
  reading it was made from.
- A selection the person made after the reading would have been replaced. The
  selection is now part of the reading.
- The clipboard could come back before a slow app had taken the words. It now waits for the field to show them.
- Typing blind, where an app tells nothing about its fields, could have reached
  a password field. That is out.
- A field could make the agent type a command that a terminal runs. Line breaks
  are now refused there. The review asked to allow line breaks only in fields
  known to be ordinary text. Nothing says that of a field, and an email without
  line breaks is no help, so the rest of the risk is written down above.
- A separate call to offer a field could name a turn that never came, or
  another window's turn. The message itself now carries the offer.
- The rule of who may use the screen would have been a check in Rust. Cedar
  gets the facts, and refusals are recorded too.

The second round said no once more, with four points:

- An app that hangs could take the same words twice. The model could not show
  it, because a paste always landed there. It can now fail to, and the host then
  types nothing more there.
- Command+Z had no rule. It has one now, and typing is always a paste.
- Slack and VS Code would have told Nessa nothing. Their switch is now turned on.
- The line breaks above.

The third round found four more. Three came from one mistake: the clipboard was
treated as borrowed by a field or a turn, while there is one for the whole Mac.
It now has one owner in the host.

- A letter typed just before the paste looked like "something else" and ended
  the wait, so the app could paste the person's own clipboard.
- A new ask could type behind a paste that was still stuck.
- Where macOS asks before the clipboard is read, every request would have been
  refused, with nothing the person could do.
- Replacing text had no steps of its own. It has now, with its own rule.

The fourth round said go, once it was written down when an app stops being
stuck. That is in the state page now.

A review of the guess and the reply said no. For the guess, it changed:

- An agent could measure the answer from the bottom, and a right guess would be
  called wrong. It is now the same number as in the drawing's points.
- The words and the picture could disagree unseen. A thin line now shows the answer.
- With the answer near the middle, pressing Check at once was right.
- A drag that slipped off the card would have been cut off by the host.

For the reply, it changed:

- `window.screenEnded` also came for a turn that went on, so a reply would have
  opened in the middle of it. The event now says which.
- Sending the reply itself would have looked like a newer message and closed the
  card.
- A reply to a chat that is gone would have gone to the chat for asks.
- The card would have kept the keyboard for as long as it was left alone.

A review of the marks and drawings said no as well. What it changed:

- A step could be read as a change or as a whole. It is now a whole.
- The canal lock of the mock could not be drawn: water has to rise, gates slide
  out, and the order of the parts matters.
- Next is pressed with the mouse on the card, so starting the time there would
  have taken the card away from under it.
- Marks can fill the screen, so "never covered" could not hold. The rule now
  says which place wins.
- Marks would have stayed over another app after switching to it.

A review of the clicks said no. What it changed:

- The agent alone said how risky a click is, and a page can talk an agent into
  calling Send harmless. The host now reads the thing itself and can only be
  stricter, also for the rest of that ask.
- The card showed the agent's name for the thing. It now shows the real one.
- A Tab typed for the app just as the card came up would have been a yes. The keys
  are now taken only after a quiet second.
- A click could land on what had moved into that place meanwhile. The thing is read
  again right before.
- A click that changes things, left alone, would have told the agent to wait and
  come back, with a second answer later. The one call now stays open instead, for 45
  seconds, and has one answer and one record.

A review of the built clicks found three ways it did less than it said:

- A click the agent called `changes` was forgotten when it was refused, so the same
  one, asked again as `asked`, was made with no card.
- The quiet second began when the click was asked for, not when the card showed.
- A No pressed right after a Yes was dropped, though nothing was clicked yet.
