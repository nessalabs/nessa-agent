---
name: nessa-workflows
description: Write or change a Nessa workflow - steps that run one after the other, with an agent's work, scripts, questions and yes-or-no turns - so your person can watch it and press Run.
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

Do only what was asked: don't add steps your person did not ask for. You can't start a run. Say in a sentence or two what you built, and that they can press Run.

If a run failed, `read_workflow` shows the step and why.
