---
name: nessa-workflows
description: Write or change a Nessa workflow - steps that run one after the other, with an agent's work, scripts, questions and yes-or-no turns - so your person can watch it and press Run, or it starts by itself. Also for sending a message to a chat at a time or again and again.
---

# Writing a workflow

A workflow is steps and links. Your person sees it as a map with a sentence for each step, and most of them don't read code. Use plain words in every `name` and `text`.

## Steps

A `stepId` is letters, digits and `_`, at most 40, and doesn't begin with a digit, so a script can say `steps.find_order`.

- `start`: exactly one, and nothing leads to it. What a run starts with is `start` in every script.
- `agent`: an agent does what `text` says and its last message is what the next steps get. It has its own tools: reading mail, changing files and looking things up belong here. It is told what the steps before it gave.
- `script`: `code` works something out from what is there. It has no network, no files and no clock but `now`.
- `if`: `text` is the condition in plain words, such as "the order is more than 30 days old". `code` decides it and must give `true` or `false`.
- `ask`: asks your person the question in `text`, and the run waits for their yes or no.
- `stop`: a deliberate end. Nothing follows it.

A link says what happens after what. From an `if` or an `ask` each link says `when`: `yes` or `no`, and both must lead somewhere. Two links from one step run side by side. A step that two ways lead to waits for both, and runs if either was taken. There are no loops.

An `agent` step works in a new chat. Give it `sessionId` to ask in a chat that is already there: the message waits its turn in that chat, and the step ends when it is answered.

## Starting by itself

`starts` beside `steps` says when: `{ "atMs": 1772352000000 }` for once, or `{ "cron": "0 9 * * 1-5", "timeZone": "Europe/Paris" }` for again and again, at least five minutes apart. Use your person's time zone. Leave `starts` out and it runs only when your person presses Run. If it is off, `read_workflow` says why, and saving it turns it on again.

Only a message to send later needs no workflow of your own: `schedule_message` sends it to this chat or another, `list_schedules` shows what is ahead, and `delete_schedule` ends one. To check in on yourself, schedule a message to your own chat, and delete it once there is nothing left to check.

## Scripts

`code` is one JavaScript function that gives a JSON value:

```js
({ start, steps, now }) => (now - steps.find.orderedAt) / 86400000 > 30
```

`steps` holds what each step before it gave, by `stepId`. An agent gives text, so ask it for a form a script can read, such as "Answer with only the amount", and read it with care. A step that was passed by is not in `steps`.

## How to work

1. Read the workflow you were asked to change with `read_workflow`. For a new one start from what your person said.
2. Try each script with `try_script` on values like the real ones, also for what could go wrong.
3. Save with `save_workflow`. Your person sees the steps at once. Keep the `stepId` of a step that stays: its place on the map stays with it.
4. Look at `missing` in the answer and fill it. Leave a gap only when your person has to decide, and tell them.
5. `revision_moved` means somebody changed it since you read it. Read it again and make your change to what is there now.

Do only what was asked: don't add steps your person did not ask for. You can't start a run yourself. Say in a sentence or two what you built, and that they can press Run or when it starts.

If a run failed, `read_workflow` shows the step and why.
