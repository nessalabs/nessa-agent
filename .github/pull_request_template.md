**Before:** <!-- one sentence: what a person using the software sees today -->

**After:** <!-- one sentence: what they see once this lands -->

<!-- "Closes #N" when this finishes the issue, "Part of #N" when it does not. -->

## Background

<!--
What someone new to this code needs to follow the rest, and nothing more.
Plain words. Name the parts involved and what each one is for.
One small diagram of those parts and how they talk, if it helps.
-->

## The problem

<!--
What goes wrong, in plain words, from the side of the person using it:
"you press Send twice and the message appears twice".
Then the flow near the problem, with a diagram, marking where it breaks.
Draw the parts a reader knows (the person, the app, the server), not
functions, and make each arrow a plain sentence.
Use a technical word only when nothing simpler says it.
Full guide: the pull-requests skill, "Write it from the reader's side".
-->

## The solution

<!--
What changes, in the same plain words, and the same diagram redrawn for the
new flow, over the same parts. Then the steps, each naming the commit that
does it. A list of files and what each now does belongs in the commits.
-->

## Who owns what

<!--
One row per fact, stream, limit, decision, or state this change reads, keeps,
or adds: who owned it before (with a path), and whether this change used it,
extended it, or is its new owner, and why nothing owned it before. This is
the result of the authority review run before the push. "None" only when the
change touches no state at all.
-->

## Looks like the app

<!--
For a change to what a person sees, in text with no screenshots: the visual
coherence review's findings table, its "**Verdict:** clean" line, and
"**Reviewed head:**" with the commit it looked at, which must be the pull
request's head. This is the result of the visual coherence review run before
the push. When a view or
style file changes but nothing on screen does, write "**Verdict:** no
visible change:" and why. "None" when no view or style file changes.
-->

## How we checked it

<!--
Short bullets in plain English: what was asked, what we did to show it now
works, and what we did not run and why. No test-name lists.
A diagram where it helps. No screenshots: describe what a person sees in words.
Start with the change's size, small or full, and why. For a full UI change, add
the UX note. For a change to UI, gateway, ACP, or MCP behavior, add the
evaluation run. CODING_STANDARDS.md says what each holds.
-->

## What we missed

<!--
One line per real problem someone else found after this pull request opened,
or that had already shipped and this one fixes. Classes, who, and what counts
are in CODING_STANDARDS.md, "What we missed":
- **stale** (codex, 9f1a51e): a slot call could post after its page closed.
- **ui** (shipped, #2233): toolbar icons sat under the Add button.
Write "None" until something is found, and "None: why" when a review bot
commented but every comment was rejected.
-->

## Tradeoffs and follow-ups

<!--
What this gives up (speed, memory, room to extend, simplicity), what it could
break later, the obvious approach we did not take and why, and what is left
for later with its issue link. Write "None" only if there is truly nothing.
-->

## Rollout

<!--
Breaking changes, data migrations, settings to change, and how to undo this
if it goes wrong. Write "Nothing special" when a plain merge and revert are
enough.
-->

<!-- Template owned by nessalabs/skills: skills/engineering/pull-requests/references/pull_request_template.md. Change it there first. -->
