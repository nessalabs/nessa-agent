# How much an agent may do without asking

## User intent

Each chat carries its own access mode (Ask, Auto, Full), chosen from the
composer's access control. The chat runs at the mode the person last committed, and the
window never shows a choice as made before it is. The sources:

- A chat carries its own tool approval mode; a change is recorded, applied to
  the agent and verified, and only then is it the chat's mode; an in-flight
  choice is never shown as confirmed
  ([ADR 231](../../../docs/adr/done/231-model-and-approval-per-conversation.md) §4, #712).
  ADR 231 refuses a change while a turn runs (`turnRunning`); the product now
  takes one mid-turn, which is divergence row D1 below.
- A choice the chat's agent or model cannot take is refused, says why beside
  the choice, and the chat stays at the mode it had; the refused mode never reaches
  the agent (ADR 231 §3).
- An agent may ask the person to raise its chat's access with
  `request_access`. Only a turn the person started may ask; the card is in
  Nessa's own words with the agent's reason, Not now is the recommended choice,
  and only the person's own access command raises it
  ([agent thread tools](../../../docs/design/agent-thread-tools.md),
  `request_access`).
- A thread an agent starts never starts above its parent's access, and outside
  a channel it starts in Ask ([agent thread tools](../../../docs/design/agent-thread-tools.md);
  [swarm access](../../../docs/state/services/gateway/swarm-access.md), SpawnNeverRaises).
  Inside a channel a child keeps the channel start owner's current preset.

## Observations and assumptions


- In Ask, each agent's own harness decides which tool kinds ask; Nessa does
  not gate each call by mode. Which kinds ask is checked against the real CLIs
  nightly, not against the mock (swarm plan v3, S1-gap).

## Requirements

- **ACCESS-001**: A mode picked in the composer is the chat's mode once the gateway confirms it, the next turn runs at it, and the composer never shows a mode the gateway has not confirmed, save a pick that is on its way or kept until the chat is at rest (ACCESS-008).
  Required scenarios: pick-auto-then-full, pick-while-idle-applies-to-next-turn
  Tier: pr
- **ACCESS-002**: A mode the chat's agent or model cannot take is refused with a reason beside the choice, the chat stays at its mode, and the agent never runs at the refused mode. The menu keeps such a mode in its list, dimmed, with "Not on this model", so it can't be picked: a chat goes by what the gateway says it offers, a chat not yet started by what its next model offers, and with neither known nothing is dimmed.
  Required scenarios: unavailable-mode-refused, unavailable-mode-cannot-be-picked, unavailable-mode-cannot-be-picked-webkit
  Tier: pr
- **ACCESS-003**: Raising the mode while a turn waits on a review allows that review without a click, and the rest of the turn asks nothing the new mode allows (held on divergence row D1).
  Required scenarios: raise-allows-the-open-review
  Tier: merge
- **ACCESS-004**: An agent's request for more access shows Nessa's question and the agent's reason with Not now recommended; Approve raises the chat by the person's own command, the agent's next turn runs at the raised mode, and the card lists what was allowed. In the menu-bar panel the same request is asked on top of the message box ([PANELASK-007](../desktop/panel-permission-question.md)).
  Required scenarios: approve-raises-the-chat, not-now-keeps-the-mode
  Tier: merge
- **ACCESS-005**: A thread an agent starts begins at the access the agent asked for when it is within its parent's, and asking above it makes nothing; with none asked, it begins in Ask outside a channel and at the channel's current preset inside one, never above its parent's access.
  Model rules: gateway-create-thread-access#NeverAboveTheCaller, gateway-create-thread-access#RefusalMeansNoThread, gateway-create-thread-access#DefaultAccessUnchanged
  Required scenarios: thread-starts-at-or-below-its-parent
  Tier: merge
- **ACCESS-006**: Every model of Claude, Codex, Antigravity, Kiro and OpenCode offers Full access, on every system, whether or not Nessa has tested it, and so does a model a person adds in the gateway's override file; only Auto waits for a test of the model. When the agent itself refuses Full, the chat keeps its mode and says so.
  Required scenarios: full-on-every-claude-and-codex-model
  Tier: pr
- **ACCESS-007**: An agent with no full access setting of its own (Antigravity, Kiro), or whose own setting is fixed when it starts (OpenCode), keeps asking in Full, and Nessa allows each ask once, at once, by Cedar's `review.full_access`, attributed to the preset and not to a person. A review hook's refusal and a remembered deny still win, a review offering no allow for one request stays the person's, and nothing is allowed while a change of mode is unconfirmed.
  Required scenarios: full-allows-what-the-agent-asks, full-allows-what-opencode-asks
  Tier: pr
- **ACCESS-008**: In the menu-bar panel a person changes Tool approval while the agent works or asks something, as in the window. A change the gateway takes holds from then on, and a raise to Full allows the question that waits. One it refuses while work is under way or messages wait is kept, shown as picked with no notice, and asked for once more when the chat is at rest. Picking the mode the chat runs at drops what is kept, and so does a change made elsewhere that the panel sees. A refusal with no work in the way is said.
  Required scenarios: panel-picks-access-during-a-turn, panel-picks-access-during-a-turn-webkit, kept-while-messages-wait, every-order-ends, dropped-by-another-change, refusal-at-rest-is-said
  Tier: pr

## Divergence rows

| Row | Ask | Intent says | Code says | Source | Signed |
|---|---|---|---|---|---|
| D1 | change the mode while a turn runs, including one waiting on a review | ADR 231 §4: refused `turnRunning`, no provider change; "apply at the next turn" rejected. `agent-thread-tools.md` also speaks of "a change held for a turn's end" | taken at once; a raise allows the open review and the turn asks nothing more the new mode allows (stress steps `switch`, `raise`; `agent-thread-tools.md`: "The composer's own picker changes a running turn's access at once") | ADR 231 §4; agent thread tools, `request_access` | |

## Plan

- [ ] `stories` Stories for ACCESS-001 to ACCESS-008; the access mode record is read from the owner the census names.
- [ ] `delete` The old steps switch, raise, refused-access and accessRequest and the check mode-publication, with their receipts.
