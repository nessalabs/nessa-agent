# Sending from the panel's message box

## User intent

Saurav, 2026-12-30, about the menu-bar panel: "i also dont like how we have the
queue and steer always showing like that in the floating panel". Asked whether
to remove the switch or show it only while typing, Saurav chose "Remove them,
always steer".

Saurav, the same day: "when i type a prompt and press command enter take that
prompt and spin up a new tab with that please? dont take me to that tab just in
the background".

Tracking issue: `#3361`.

## Observations and assumptions

- The main window has no such switch. It lets a message join the running answer
  unless other messages already wait, so nothing typed later overtakes one typed
  earlier ([mid-turn input](../agents/mid-turn-input.md)). The panel takes the
  same rule from the same function.
- A new chat asks before it acts, whatever the chat it was typed in may do.
- Images are stored per chat, so a prompt with images uploads them again to the
  new chat before it is sent.
- The panel followed only the chat on screen, so a chat behind it looked busy
  until it was opened. A connection holds at most
  `maxConnectionFollows` follows (64). Chats behind take at most half of them, so
  the chat on screen and the panel's own lists always have room. Past that, a
  working chat is followed when another one is done.
- Tabs restored when the panel starts are not known to be working until they are
  opened, so PANELSEND-004 covers chats sent to since then.
- With more tabs than dots, a folded tab's work is not shown on the edge dot. That
  is the shared tab strip's
  ([nessa_ui 252](https://github.com/nessalabs/nessa_ui/issues/252)).
- Inside a list or a code block Return starts a new line, and Command+Return was
  the key that sent from there. It now sends to a new tab, so a message that
  ends in a list is sent here after leaving the list with an empty line.

## Requirements

- **PANELSEND-001**: A message sent while an answer runs joins that answer, with no control to choose otherwise. It waits its turn when other messages already wait, or when the agent takes none mid-turn.
  Required scenarios: joins-a-running-answer, waits-behind-others, no-switch-in-the-panel
- **PANELSEND-002**: Command+Return (Control+Return off the Mac) sends what is in the message box, its files included, as a new chat in a tab behind this one. The person stays where they are, with an empty message box. The new chat has the agent and model shown beside the message box, and asks before it acts.
  Required scenarios: moves-the-prompt, takes-the-model-shown, a-held-key-sends-once, panel-sends-a-prompt-to-a-new-tab
- **PANELSEND-003**: A prompt that cannot be sent stays in the message box it was typed in, with the reason. One whose images are still uploading waits in its new tab and is sent once, when they are stored. One that fails there stays in that tab, which is marked as needing the person.
  Required scenarios: refused-prompt-stays, waits-for-its-images, failed-image-keeps-the-prompt, edited-while-it-waits, closed-while-it-waits, gateway-away-while-it-waits, return-while-it-waits, marks-what-was-not-sent
- **PANELSEND-004**: A chat behind the one on screen is followed for as long as it works. Its dot glows until it is done, and also while its prompt waits for images.
  Required scenarios: follows-while-it-works, leaves-room-for-the-chat-on-screen

## Order of events

| While a prompt waits for its images | What happens |
| --- | --- |
| the images are stored | it is sent once |
| an image fails | nothing is sent; the prompt, the reason and the mark stay on that tab |
| the person changes its words or its files | it is theirs again and is not sent by itself |
| the person presses Return there | the usual answer: images are still uploading; it is sent when they are stored |
| its chat is deleted elsewhere | nothing is sent; the reason and the mark show on that tab |
| the tab is closed | nothing is sent |
| the gateway goes away during an upload | the upload fails, as above |
| the gateway goes away after the images are stored | it waits until the gateway is back, then is sent once |

## Verification

- `src/conversation/model/joins-answer.test.ts`
- `src/conversation/application/usecases/send-aside.test.ts`
- `src/panel/application/unsent-tab.test.ts`
- `src/panel/ui/send-aside.test.ts`
- `src/panel/ui/composer-keys.test.ts` and `src/panel/ui/use-composer.test.ts`
- `verification/eval/desktop/stories/panel-send-aside.ts`
