# A missing agent says so in a few words

## User intent

The card shown when an agent's program is not on the computer was a sentence
("Claude isn’t installed on this computer. Install it, then retry."). Saurav
asked for it to be very short, with only Retry and Close, and to reuse the
look of the expired sign-in card: the agent's icon, then a few words
(project thread, 2026-12-12: "Just have retry and close, and Claude isn't
installed in this computer … we can repurpose that to just show Claude icon,
and then agent not installed").

## Decisions

- The sign-in card's frame (the agent's mark on its own light, a title, an
  optional line, actions) is one component, `AgentMarkCard`
  (`src/provider-authentication/ui/agent-mark-card.tsx`). The expired sign-in
  card and the setup card both draw it, so they cannot drift apart.
- The setup card uses that frame whenever nothing needs filling in: not
  installed, can't run here, couldn't check, ready, and while it checks. It
  keeps the long card only when the agent needs signing in, because that
  state carries the sign-in button and the key form.
- The mark already names the agent, so the title is the few words alone:
  "Claude isn’t installed", "Claude can’t run here", "Couldn’t check Claude",
  "Claude is ready". There is no second line.
- Retry is the card's one strong button; Close stays to its right
  (KIROSI-006 in [kiro-sign-in](kiro-sign-in.md) owns where Close sits and
  what it does).
- Nothing about readiness changes. The card's states, the checks that set
  them, and the stale-answer guard (`generation`, `revision`) stay as they
  were; this is a change in how one state is drawn, so it adds no model.

## Requirements

- **AGENTMISS-001**: When a described agent's program is not installed, its
  setup card shows the agent's mark, the title "{name} isn’t installed" and no
  other line, and offers only **Retry** and **Close**. Retry reads readiness
  again; Close hides the card.
  Required scenarios: short-card, any-agent, short-card-in-chat

## Verification

- AGENTMISS-001: `[AGENTMISS-001|test|short-card]` and
  `[AGENTMISS-001|test|any-agent]` in
  `src/onboarding/ui/selected-agent-setup.test.tsx`; the story
  `verification/eval/desktop/stories/agent-missing-card.ts`
  (`short-card-in-chat`) refuses a send in a real window and checks the card,
  Retry and Close there.
