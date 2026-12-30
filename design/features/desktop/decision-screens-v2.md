# Feature: Decisions v2 screens (voice session, reasons and rules, Overview, the helper)

## User intent

The person works through every waiting decision in one place, and can talk
through the whole queue in one call instead of one call per decision. When
they go against the agent's recommendation, they can say why in a line, and
make that reason a rule for the project so its agents stop guessing. An
Overview shows how they decide across projects and in each project: totals,
decisions per day, the project's rules, what agents still guess, and the
decision helper's settings. A hidden decision helper per project screens
asks before they reach the person, sends back the ones an agent can decide
itself, and answers easy-to-undo ones; every answer it gives can be changed.

This feature file covers the screens. The backend for phases 3 to 6 is
built separately against the ports below; until then the window reads
in-memory stubs, and a window on a real gateway shows none of these screens.

Sources:

- Decisions v2 plan (rev 7) and mock, approved by Saurav on 2026-12-19
  ("Let's build this"): claude.ai/artifact/6uJepYhuew6Z4R3Azhk8FE,
  claude.ai/artifact/ESJ59NjkM6TWbqLpRaTJai.
- The split (Saurav, 2026-12-19 09:20Z): the screens are built now on stub
  ports with the structure the backend must fill; the backend follows the
  handoff doc claude.ai/artifact/TqktxkooNTcUXQxeRcwRUn.
- Backend models (plan): `DecisionSettlement`, `DecisionVoiceSession`,
  `DecisionTenets`, results in the plan's model folder.

## Observations and assumptions

- The gateway's list owns whether an ask waits; the viewer reducer
  (`decisions-viewer.ts`) owns drafts, locks, flights and the one held
  answer. The voice session changes the queue only through that reducer, the
  same way the pill does, so a voice pick and a click are one path.
- The call source (`DecisionsCallSource`) owns the call's phase and what
  was said. The window owns only which decision is in front and tells the
  source when that changes.
- The insights source (`DecisionInsightsSource`) owns totals, days, rules,
  proposals, notes, helper settings and the helper's queue. Whether a
  rule-based assumption is still current is read from the project's rules
  at its named revision, never from the ask.
- The decision helper and rules backend do not exist yet: the sample
  workspace serves in-memory stubs
  (`adapters/in-memory/sample-decision-insights.ts`,
  `adapters/in-memory/sample-decisions-call.ts`); `dependencies.ts` gives a
  gateway window neither port.

## Domain rules

- **DSCR-001**: Talk through (or V) starts one call over the whole queue; while it is on, the page's pill becomes the call pill (wave, time, what it is doing, transcript toggle, End) and the window tells the call which decision is in front. End or V ends it. With a call port, the old per-ask talk button is not shown.
  Required scenarios: talk-through
- **DSCR-002**: The call moves only connecting → listening ⇄ speaking → dropped or ended; lines are kept only while it is live, newest 200.
  Required scenarios: call-transitions
- **DSCR-003**: The voice fills a pick (with a note) through the viewer reducer, and sends only an easy-to-undo choice of an agent's ask that picks no folder, through the same hold and Undo as the pill; anything else it only fills, and the person sends it. Undo by voice takes back the held answer.
  Required scenarios: voice-sends-easy-only
- **DSCR-004**: The transcript is not shown over the page: the pill's transcript toggle opens it as a column beside the page (a bottom sheet under 700 px), with every line said.
  Required scenarios: transcript-toggle
- **DSCR-005**: Once an answer against the recommendation is sent (not while it is held), the pill asks "Why X?" (optional, with a mic, Skip), at most 3 times a window session and only when the helper's Ask me why is on. A saved reason is offered as a rule for the project when rule questions are on; Make it a rule saves it, Just this once does not.
  Required scenarios: why-against-recommendation
- **DSCR-006**: Each assumption shows its basis: the rule it rests on (its current text, or that it changed or was retired), a guess with no rule (its ⋯ menu holds Make it a rule and Not true, so the row shows one action), or found by the agent. A rule question shows "Rule question" and sorts after asks that hold up an agent.
  Required scenarios: rule-basis-read-live
- **DSCR-007**: The Overview's project filter is a searchable dropdown (All projects and each project with its count); Esc closes it.
  Required scenarios: project-filter-search
- **DSCR-008**: A project with no helper settings of its own shows the defaults from All projects as inherited, read-only, until the person picks settings just for that project.
  Required scenarios: inherited-settings
- **DSCR-009**: The Overview shows Decided, Against the recommendation, Helper guessed your pick, and Rules (or Sent back), decisions per day as one button per day with its date and counts (arrow keys move), and, for All projects, the projects table; for one project, its rules (Edit, Retire), proposals (Make it a rule, Edit, Not a rule), where agents still guess with the next rule question, and recent decisions. The Decision helper button opens the helper's own screen: one line per topic says how it is set and opens to its controls, one at a time, for All projects or the chosen project. That screen also holds the helper's notes (All projects) and the project's rules, where a person can add one.
  Required scenarios: overview
- **DSCR-010**: The queue shows when the helper is screening new asks, the answers it gave (Decided for you, with why and Change, which sends a change of plan) and the asks it sent back (with why and Show me anyway).
  Required scenarios: helper-rows
- **DSCR-011**: On the page, the pill folds into a Decide button when the person scrolls down, and opens on scroll up, a click, or a decision key; only while nothing is being typed, held or decided.
  Required scenarios: pill-folds
- **DSCR-012**: Rethink takes the person's spoken words into its field from a mic beside it, by the rules of [DICTATE-005](composer-dictation.md#requirements).
  Required scenarios: rethink-mic

## Checks

| Rule | Check |
| --- | --- |
| DSCR-001 | `src/desktop/workspace/ui/decisions/decisions-v2.test.tsx` talk-through |
| DSCR-002 | `src/desktop/workspace/model/decisions-call.test.ts` call-transitions (every phase × every event) |
| DSCR-003 | `decisions-call.test.ts` + `decisions-v2.test.tsx` voice-sends-easy-only |
| DSCR-004 | `decisions-v2.test.tsx` transcript-toggle |
| DSCR-005 | `decisions-v2.test.tsx` why-against-recommendation |
| DSCR-006 | `decision-insights.test.ts` + `decisions-v2.test.tsx` rule-basis-read-live |
| DSCR-007 | `decisions-v2.test.tsx` project-filter-search |
| DSCR-008 | `decision-insights.test.ts` inherited-settings; `sample-decision-insights.test.ts` helper-stale-rereads |
| DSCR-009 | `decisions-v2.test.tsx` overview |
| DSCR-010 | `decisions-v2.test.tsx` helper-rows |
| DSCR-011 | `decisions-v2.test.tsx` pill-folds |
| DSCR-012 | `decisions-v2.test.tsx` rethink-mic |

Preview for review: `decisions-preview.html?state=…` (queue, folded,
listening, filled, held, transcript, rethink, why, offer, saved, overview,
overview-filter, overview-project, overview-gateway, helper-settings,
helper-project, helper-rules, helper-change; `&theme=light`).

## Left to the backend

The backend replaces each stub with the gateway: `decisions.explain`,
`decisions.getOverview`, `decisions.listSettled`, `projects.changeRule`, `projects.listRules`, the
helper's queue, and the one voice grant over the queue
(`voice.startCall({place: "decisions"})`), as the handoff doc lays out. Its
eval stories and stress scenarios land with it; these screens have no
gateway behaviour to drive until then. When the session call lands, the
per-ask call (`voice/ui/decision-call.tsx`) is deleted.

Contracts the stubs fix for the backend:

- **One call owner.** The session call adapter behind `DecisionsCallSource`
  is built on `VoiceController`, the one owner of a live call. It maps
  `VoicePhase` onto `CallState` (or replaces `CallPhase` with it), so one call
  never has two state machines, and it shares the transcript limit and the
  open-call check in `voice/model/phase.ts`. Until then the
  window keeps one call at a time both ways: Talk through is off while a chat
  call is open, and a chat call that opens ends the decisions call. That
  guard has no window test yet (it needs the voice provider); the backend's
  eval story covers it once the real call lands.
- **Call clock.** `CallState.startedAtMs` is set on `live` from the window's
  one monotonic elapsed clock (`DesktopDependencies.elapsed`, the same one the
  `ClockProvider` gets), so the pill's timer survives a remount.
- **Helper settings.** `setHelper(projectId, change, baseRev)` sends one keyed
  change (`set` one key, `setEasyChoices`, `inherit`, `own`, `setModel` or
  `clearModel`) against `helper.rev`; a stale rev
  answers `stale` and the source notifies, so the window reads the current
  settings before the person tries again. The window never sends a whole
  settings object. The helper's answers and auto-pick both answer without the
  person, so they are one setting, `easyChoices`, kept with the helper's.
  Settings (`DecisionSettingsGateway`) and the helper's screen edit that record.
- **Rules.** `projects.listRules` is the only read of a project's rules; the
  rule list (`ProjectRules`, on the Overview and the helper's screen) and Rules tile, the assumption lines and "Now a rule"
  all derive from it. A rule made from an ask carries `from {askId,
  assumption?}`, and "Now a rule" matches on that, never on text. The
  per-project rule counts in the All projects table are the overview's.
- **Waiting.** How many asks wait in a project comes from the gateway's
  waiting list (`selectWaitingDecisions` by `projectId`), not from the
  overview.
- **Change of plan.** The gateway decides whether a change still has a decision
  to follow (`followUpOf`, [DHLP-012](../agents/decision-helper.md#requirements)).
  The window shows its answer and does not order sends itself.
- **Against the recommendation.** The window learns it from its own answered
  rows (`ViewerAnswered.against`), checked and spent with the "ask why" cap
  (3 per window) in one step.
