# Agent setup says what is missing in a few words

## User intent

The card shown when an agent's program is not on the computer was a sentence
("Claude isn’t installed on this computer. Install it, then retry."). Saurav
asked for it to be very short, with only Retry and Close, and to reuse the
look of the expired sign-in card: the agent's icon, then a few words
(project thread, 2026-12-12: "Just have retry and close, and Claude isn't
installed in this computer … we can repurpose that to just show Claude icon,
and then agent not installed").

Saurav then chose to move the sign-in step onto the same card as well
(decision card, 2026-12-12 09:05Z: "Yes, in a follow-up PR").

## Decisions

- The sign-in card's frame (the agent's mark on its own light, a title, an
  optional line, actions) is one component, `AgentMarkCard`
  (`src/provider-authentication/ui/agent-mark-card.tsx`). The expired sign-in
  card and the setup card both draw it, so they cannot drift apart.
- One pure rule, `setupFrame` (`src/onboarding/model/setup-frame.ts`),
  turns the answer, the card's mode and its notes into none, short or long.
  The frame is chosen from a settled answer that still asks something of the
  person. Not installed, can't run here and couldn't check use the short
  frame. A needed sign-in, an audit warning or a failed sign-in use the long
  frame: the same card with its steps underneath. Before the first answer no card shows, so
  a sign-in card never starts as the short one and jumps. While Retry reads
  again the card keeps its words and holds Retry. Ready leaves nothing to do:
  the card goes, and the unsent message's own Send again is what sends it,
  unless a saved key's audit warning must still be read.
- One live region sits before the card from the start, so a screen reader
  hears the title when the first answer fills it.
- Every setup step draws `AgentMarkCard`. The long frame is the same card
  with its steps (the "Use an API key instead" link, the key form, the audit
  warning, a failed sign-in) underneath the title row. Its title is
  "{name} isn’t signed in"; **Sign in to {name}** is the strong action and
  Retry and Close are always quiet on the long frame, also when there is no
  Sign in button (the key form's own Save is then the action). Sign in comes
  first and Close last, so the order is Sign in, Retry, Close: KIROSI-004
  puts the sign-in first and KIROSI-006 puts Close to the right of Retry. The
  expired sign-in card keeps its quiet-then-strong order, because there the
  quiet action is a second way forward (Try again), not Retry and Close. The old plain `AgentActionCard` is gone;
  `AgentActionButton` stays as the cards' button.
- The card lays out with wrapping instead of fixed breakpoints: the actions
  sit beside the title while they fit and move under it, at the trailing
  edge, when they do not, whatever the number of actions; the actions themselves wrap, trailing-aligned,
  when even one row of them is wider than the card.
- The mark already names the agent, so the title is the few words alone:
  "Claude isn’t installed", "Claude can’t run here", "Couldn’t check Claude". There is no second line.
- Retry is the short card's one strong button; Close stays to its right
  (KIROSI-006 in [kiro-sign-in](kiro-sign-in.md) owns where Close sits and
  what it does).
- Nothing about readiness changes. The card's states, the checks that set
  them, and the stale-answer guard (`generation`, `revision`) stay as they
  were; this is a change in how one state is drawn, so it adds no model.

## Requirements

- **AGENTMISS-001**: When a described agent's program is not installed, its
  setup card shows the agent's mark, the title "{name} isn’t installed" and no
  other line, and offers only **Retry** and **Close**. No card shows before
  the first answer. Retry reads readiness again and keeps the card's words
  until the answer; a ready answer removes the card. Close hides it.
  Required scenarios: short-card, any-agent, no-swap, retry-keeps-frame, spoken, frame-table, short-card-in-chat
- **AGENTMISS-002**: When a described agent needs signing in, its setup card
  is the same frame: the agent's mark and "{name} isn’t signed in", then
  **Sign in to {name}** as the one strong action when the host can open the
  sign-in, and quiet **Retry** and **Close**. The key form, when offered,
  sits inside the card under the title row, and every action stays inside
  the card.
  Required scenarios: no-swap, sign-in-button, sign-in-card-in-chat

## Verification

- AGENTMISS-001: `[AGENTMISS-001|test|short-card]` and
  `[AGENTMISS-001|test|any-agent]`, `[AGENTMISS-001|test|no-swap]` and
  `[AGENTMISS-001|test|retry-keeps-frame]`, `[AGENTMISS-001|test|spoken]` in
  `src/onboarding/ui/selected-agent-setup.test.tsx`; `[AGENTMISS-001|test|frame-table]`
  in `src/onboarding/model/setup-frame.test.ts`; the story
  `verification/eval/desktop/stories/agent-missing-card.ts`
  (`short-card-in-chat`) refuses a send in a real window and checks the card,
  Retry and Close there.
- AGENTMISS-002: `[AGENTMISS-001|test|no-swap]` also checks the sign-in title
  on the frame; the stories `verification/eval/desktop/stories/agent-sign-in-card.ts`
  (`sign-in-card-in-chat`: the host cannot open the sign-in, so the key form
  shows inside the card); `[AGENTMISS-002|test|sign-in-button]` in
  `src/onboarding/ui/selected-agent-setup.test.tsx` (Sign in to Claude is the
  one strong action; the test gateway offers no sign-in account, so the window
  story cannot reach the button).
