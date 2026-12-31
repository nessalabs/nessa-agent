# Feature: Reminders in the window

## User intent

Saurav, 2026-12-30: "sometimes i dont want to look into those since we have
chats view i think we are in a good position there to have a parked thread
section"; "They can define their own 4 presets, and we should also maybe put
when their uses limit resets"; "nice if we had a nice calendar view instead of
this default one… Same with the time view"; and of the prototype: "lets
impmeent that reminder thing".

Issue `#3378`. What is kept, and by whom, is in [Reminders on chats](../gateway/reminders.md).

## Observations and assumptions

- The Chats page is where a person looks over their chats, so what is set aside
  has its place there.
- A chat keeps working while it is set aside. If it then needs the person it
  stays there, marked, and is still among their decisions.
- "Parked" is taken: it is what a tab beside the add button is.
- Nessa learns when an agent's limit resets only once a chat has hit it. The
  window offers that time when a chat it has loaded, of the same agent on the
  same gateway, was told it.

## Decisions

- **Two new groups.** "Reminders", above everything but the coordinator, for
  chats whose time has come. "Set aside", under Working, for the rest.
- **Setting aside closes the chat's tab.** The person has just said they do not
  want to look at it. Undo opens it again.
- **A due chat stays due** until the person writes in it, clears the reminder or
  sets another. Opening it is not enough.
- **A change shows at once** and is taken back, with a message, if it was refused.
- **Presets belong to this window's app**, the reminders to the gateway.
- **The coordinator's chat has no reminder.** It stands for its project.

## Who owns what

| Fact | Owner |
|---|---|
| What is shown while changes are out | `src/desktop/reminders/model/reminders.ts` |
| The order changes are sent in, and how often one is tried | `src/desktop/reminders/application/reminders.ts` |
| Presets, days, months, and what a typed time means | `src/desktop/reminders/model/times.ts` |
| When an agent's limit resets | `src/desktop/workspace/model/known-reset.ts` |
| Which group a chat is in | `src/desktop/issues/model/project-chats.ts` |
| Closing and opening the chat's tab | `src/desktop/issues/adapters/store/set-aside-commands.ts` |

## What is shown while a change is out

| While | This happens | Then |
|---|---|---|
| nothing is out | the person sets a reminder | it shows at once |
| a set is out | the gateway's picture arrives without it | the set still shows |
| a set was answered | a picture at that revision or later arrives | the picture shows |
| a set was answered | an earlier picture arrives late | the set still shows |
| a set is out | it is refused | what the gateway keeps shows, and a message says so |
| a set is out | no answer comes | the same request again, four times at most |
| a set is out | the person sets another time | the newest shows, and is sent after the first |
| anything is out | the gateway refuses to be followed | no reminder is offered there |
| shown | the connection is lost | what was last known stays |

## Rules

- **CHATREMIND-001**: On the Chats page a chat that is set aside is under Set aside and in no other group, the soonest first and those with no time last. From its time on it is under Reminders. What it is doing still shows on its row. The coordinator has no reminder.
  Required scenarios: chat-reminder-chromium, chat-reminder-webkit
  Check: `src/desktop/issues/model/project-chats.test.ts`
- **CHATREMIND-002**: A change shows at once, until a picture that holds it or a refusal. Changes for one gateway go one at a time and in order. One with no answer is sent again under the same request id.
  Check: `src/desktop/reminders/model/reminders.test.ts` (every reachable state), `src/desktop/reminders/application/reminders.test.ts`
- **CHATREMIND-003**: A reminder is set on the gateway the chat runs on, and only then cleared wherever another is kept. No reminder is offered for a chat on a gateway that has not answered. A gateway whose connection is lost keeps what it last said; one that is removed is left.
  Check: `src/desktop/reminders/application/reminders.test.ts`, `src/desktop/reminders/adapters/gateway-reminders.test.ts`
- **CHATREMIND-004**: The menu offers the person's four presets with the time each one means. A preset whose time has passed cannot be chosen. Presets that cannot be read are the four they began as.
  Check: `src/desktop/reminders/model/times.test.ts`
- **CHATREMIND-005**: When a limit's reset is known for the chat's agent on its gateway, and is ahead, the menu offers it.
  Check: `src/desktop/workspace/model/known-reset.test.ts`
- **CHATREMIND-006**: Once the gateway has taken the reminder, the chat's tab closes and a notice says so, with Undo, which brings back both the tab and what the reminder was. When it is refused, or was cleared or set again before the answer, the tab stays. Beside another chat, only its pane closes, and a split in a tab that is not in front stays as it is.
  Check: `verification/eval/desktop/chat-reminder.ts`, `src/desktop/issues/ui/set-aside.test.tsx`
- **CHATREMIND-007**: A reminder that is due shows one card, which stays until it is closed, its chat is opened in any way, or the reminder is cleared or put off anywhere. A coordinator has none. Its button opens the chat, and the reminder stays until it is answered, cleared or set again.
  Check: `src/desktop/issues/ui/set-aside.test.tsx`
- **CHATREMIND-008**: Pick a time shows a month and the times of a day. A time can be typed. No past day or time can be set.
  Check: `verification/eval/desktop/chat-reminder.ts`, `src/desktop/reminders/model/times.test.ts`, `src/desktop/reminders/ui/reminder-dialogs.test.tsx`

## Not here

An alert outside the window, a limit's reset before a chat has hit it, and
presets shared between a person's computers.
