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

A downstream report (project thread, 2026-12-12) showed a found program that
could not be verified, for example one below the supported version or one
that could not be run safely, being called "not installed". The person then
reinstalls what they already have. That case gets its own few words.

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
  "{name} isn’t signed in"; **Sign in** is the strong action (the title already names the agent) and
  Retry is quiet on the long frame, also when there is no Sign in button (the
  key form's own Save is then the action). Sign in comes first, then Retry
  (KIROSI-004); Close is an icon-only ✕ after them (KIROSI-006, Saurav
  2026-12-17: too many buttons), which keeps its size when the buttons wrap. "Use an API key instead"
  is a quiet link right under the title, not a row of its own. The
  expired sign-in card uses the same strong-then-quiet order, Sign in then Try
  again, so every card in the family reads alike. The old plain `AgentActionCard` is gone;
  `AgentActionButton` stays as the cards' button.
- The card lays out with wrapping instead of fixed breakpoints: the mark sits
  beside a body of title and actions. The actions sit on the title's row,
  at the trailing edge, while the title's own width and theirs fit; when they
  do not, they move under the title and span its full width in equal-ish
  buttons, the way the send failure card's Send again does (Saurav
  2026-12-17: a short row of buttons on the right under a title looks
  broken). The title never wraps early to make room. The mark lines up with the title's first
  line, and the actions themselves wrap only when even one row of them is
  wider than the card. Lightbox draws every card at 320, 480 and 720 px in
  `src/provider-authentication/ui/agent-mark-card.states.tsx`.
- The mark already names the agent, so the title is the few words alone:
  "Claude isn’t installed", "Claude can’t run here", "Couldn’t verify Claude",
  "Couldn’t check Claude". There is no second line.
- "Couldn’t verify" is its own readiness, `unverified`. `found_program` in
  the server's composition is the one place that decides a found program
  was refused (outdated, blocked, shadowed, invalid, changed, managed) and
  answers `Unusable`; the gateway's `Readiness::from_host` turns `Unusable`
  into `unverified`. "Couldn’t check" stays the absence of any
  answer. The card does not say which reason: the agent's runtime status
  already names it, and the card keeps to a few words.
- Retry is the short card's one strong button; Close stays to its right
  (KIROSI-006 in [kiro-sign-in](kiro-sign-in.md) owns where Close sits and
  what it does).
- The card's states, the checks that set them, and the stale-answer guard
  (`generation`, `revision`) stay as they were. AGENTMISS-003 adds one
  readiness value, a pure function of the host's answers with no timing of
  its own, so its evidence is a table of every host answer pair that involves
  `Unusable` (the other pairs keep their existing tests) rather than a model.

## Requirements

- **AGENTMISS-001**: When a described agent's program is not installed, its
  setup card shows the agent's mark, the title "{name} isn’t installed" and no
  other line, and offers only **Retry** and **Close**. No card shows before
  the first answer. Retry reads readiness again and keeps the card's words
  until the answer; a ready answer removes the card. Close hides it.
  Required scenarios: short-card, any-agent, no-swap, retry-keeps-frame, spoken, frame-table, short-card-in-chat
- **AGENTMISS-002**: When a described agent needs signing in, its setup card
  is the same frame: the agent's mark and "{name} isn’t signed in", then
  **Sign in** as the one strong action when the host can open the
  sign-in, and quiet **Retry** and **Close**. The key form, when offered,
  sits inside the card under the title row, and every action stays inside
  the card. On a narrow card the buttons take one full row in equal widths
  and Close sits in the top corner beside the title.
  Required scenarios: no-swap, sign-in-button, sign-in-card-in-chat, card-actions-wrap-full-width

- **AGENTMISS-003**: When the host found an agent's program but refused it
  for any reason other than still looking, missing or unresolved, setup
  reports `unverified`, never
  `not-installed`, and the card shows the agent's mark, "Couldn’t verify
  {name}", **Retry** and **Close**, on the short frame.
  The setup list's note for that agent reads "Couldn’t verify".
  Required scenarios: readiness-table, host-mapping, unverified-card, unverified-note, unverified-wire, frame-table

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
  shows inside the card) and `verification/eval/desktop/stories/agent-card-wrap.ts`
  (`card-actions-wrap-full-width`: in Chromium and WebKit the actions share the
  title's row in a wide pane with Close after them, and at 260 px they move
  under it and span its width, inside the card, the buttons equally wide and
  Close in the top corner on the title's first line, clear of the title); `[AGENTMISS-002|test|sign-in-button]` in
  `src/onboarding/ui/selected-agent-setup.test.tsx` (Sign in is the
  one strong action; the test gateway offers no sign-in account, so the window
  story cannot reach the button).
- AGENTMISS-003: `spec_agentmiss_003_a_found_program_that_could_not_be_verified_is_not_called_missing`
  in `crates/nessa-gateway-machines/tests/agents/domain.rs` (`readiness-table`, every
  pair involving `Unusable`, plus the not-installed rows); `spec_agentmiss_003_a_found_program_that_cannot_be_used_is_unusable_not_missing`
  and `spec_agentmiss_003_each_refusal_maps_to_its_readiness_answer` in
  `crates/nessa-server/tests/composition/current_agent.rs` (`host-mapping`:
  every refusal through `found_program`, the one mapping the host-adapter,
  keyed and catalog agent paths all call);
  `[AGENTMISS-003|test|unverified-card]` in
  `src/onboarding/ui/selected-agent-setup.test.tsx`;
  `[AGENTMISS-003|test|unverified-note]` in `src/onboarding/ui/onboarding.test.ts`;
  `[AGENTMISS-003|test|unverified-wire]` in `src/onboarding/adapters/agents.test.ts`;
  `[AGENTMISS-001|test|frame-table]`
  covers `unverified`. No eval story: the eval world runs every agent as a
  configured command, so the setup route answers `not-configured` for a
  program the host found, and a planted program never reaches this rule
  there. The wire name is checked by `each_answer_of_the_machine_has_its_name`
  and `the_setup_screen_knows_every_name` in
  `crates/nessa-gateway-machines/tests/agent_programs/readings.rs`.
