# Choosing the agent and model, and when an agent cannot work

## User intent

A person picks which agent and model a chat runs on from the composer's
picker, can switch a chat to another agent or fork it, and is told plainly
when the agent cannot work (not signed in, out of usage). The sources:

- A chat carries its own model, picked in the composer
  ([ADR 231](../../../docs/adr/done/231-model-and-approval-per-conversation.md)).
  A pick is staged in the window and the next message asks for it first and
  goes only once the change is confirmed
  ([conversation handoffs](../../../docs/design/conversation-handoffs.md),
  "Switch"); a change the agent refuses settles on its own and says why, and
  Send waits until the change settles
  ([model change settle](../../../docs/state/services/gateway/model-change-settle.md), #1399).
  ADR 231 §2 fixed the model at creation; the later handoff design supersedes
  it.
- Switching a chat to another agent, or forking it from a row's More menu,
  carries the chat on in a new session that is given the earlier turns once,
  in its first turn; three racing forks into one id make one fork
  ([conversation handoffs](../../../docs/design/conversation-handoffs.md), #1080, #1335).
- A switch to an agent that is not signed in is refused before anything
  reaches either agent, the picker says why, and no switch is recorded (#1399).
- The picker names each configured agent by the display name the gateway
  describes; the window keeps no list of its own
  ([agent descriptors](agent-descriptors.md), AGENT-002).
- A new chat the person types into the default channel without picking a
  model runs on the gateway's default agent: the one its config selects, or
  its one configured agent. `agents.list` names it (`defaultAgent`), and the
  window starts the default channel's new sessions on that agent's default
  model rather than on the agent first-run setup offers (eval E4 found
  Claude chosen on a Codex-only gateway, 2026-12-08). Handing an issue to an
  agent offers the agents the project's gateway runs, the one its project
  starts on first.
- A sign-in failure is final: the turn fails once and is not retried, the chat
  shows one card that signs this computer's agent in and sends the message
  again; Try again or any new message takes the card away
  ([sign-in recovery](../../../docs/state/services/sdk/sign-in-recovery.md), #501).
- A turn a usage limit ends shows the usage-limit card and is not resumed as
  a passing failure; a project preference, off by default, schedules one
  continuation for when the limit resets; the next message is sent normally
  ([usage limit continuation](../../../docs/design/usage-limit-continuation.md), #1075).
- Settings › Advanced › Mock agents swaps an agent for its mock after a
  gateway restart, and the chat's chip says Mock only once it runs on the mock
  (Saurav, 2026-12-07, nessa-agent#1949).
- How agents talk: the person's own words for Threads, saved only on Save,
  reach chats started after it; a chat started before keeps its style and its
  agent is not restarted (nessa-agent#1627).

- An agent's native runtime is downloaded on demand, pinned to the version
  Nessa ships, for this host, and `nessa install-agent` reports what it
  installed as JSON on stdout and nothing else there
  ([ADR 173](../../../docs/adr/done/173-fetch-agent-runtimes.md),
  [machine-readable command output](../../../CODING_STANDARDS.md#machine-readable-command-output),
  [codebase structure](../../../docs/codebase-structure.md), `install-agent`).

## Observations and assumptions

- AGENTSEL-011 holds when the window's catalogue lists at least one model
  the gateway's default agent runs. Until the window has read a gateway's
  `agents.list` once, that gateway's index read fails and is asked again on
  the retry clock, so no new chat starts there on a guess. When the catalogue
  lists no model the default agent runs, the default channel offers no new
  chat: this build of the window cannot run that agent's models.

- The real CLIs' sign-in and usage-limit frames are recorded fixtures; the
  mocks replay them. A pin change re-records them (AGENT-008).

## Requirements

- **AGENTSEL-001**: The gateway describes every configured agent once, in its own order, and the picker lists each configured agent's models once, under its model company's name or the agent's described name, never under another agent's name or a bare provider id.
  Required scenarios: picker-names-described-agents
  Tier: pr
- **AGENTSEL-002**: A model picked in the composer is staged and made by the next send; that turn and the ones after run on it.
  Required scenarios: model-applied-by-next-send
  Tier: pr
- **AGENTSEL-003**: A model change the agent refuses, even mid-turn, settles on its own and says why; Send waits until a change settles, nothing is left pending, and the next message is answered.
  Required scenarios: refused-change-settles, next-message-waits-for-the-change
  Tier: merge
- **AGENTSEL-004**: Switching a chat to another agent, or forking it, carries it on with the earlier turns given once, in the first turn of the new session, on the agent and model asked for; racing forks into one id make one fork.
  Required scenarios: switch-from-the-picker, fork-from-the-row, racing-forks-make-one
  Tier: merge
- **AGENTSEL-005**: A switch to an agent that is not signed in is refused, the picker says so, no switch is recorded, and the next message runs on the agent the chat was on.
  Required scenarios: switch-to-signed-out-agent-refused
  Tier: merge
- **AGENTSEL-006**: A turn the agent refuses for sign-in fails once, is not retried, and shows one sign-in card offering this computer's sign-in and Try again; Try again or a new message takes the card away.
  Required scenarios: sign-in-card-then-try-again
  Tier: pr
- **AGENTSEL-007**: A turn a usage limit ends shows the usage-limit card naming when it resets, is not resumed as a passing failure, and the next message is answered; with the project preference on, one continuation is scheduled for the reset.
  Required scenarios: usage-limit-card-then-next, continuation-scheduled-when-preferred
  Tier: pr
- **AGENTSEL-008**: Turning on an agent's mock in Settings applies after the gateway restarts, and only then does the chat run on the mock and its chip say Mock.
  Required scenarios: mock-applies-after-restart
  Tier: merge
- **AGENTSEL-009**: The person's own words for how Threads talk reach chats started after Save, and a chat started before keeps its style without its agent restarting.
  Required scenarios: own-words-reach-new-chats
  Tier: merge
- **AGENTSEL-010**: An agent missing from this computer is downloaded on demand at the pinned version and then answers a turn; `nessa install-agent` puts its report, and only its report, on stdout.
  Required scenarios: download-then-answer, install-report-on-stdout
  Tier: full
- **AGENTSEL-011**: A chat typed into the default channel with no model picked runs on the gateway's default agent (`agents.list` `defaultAgent`) and that agent's default model.
  Required scenarios: home-composer-runs-on-gateway-default
  Tier: pr

## Plan

- [ ] `stories` Stories for AGENTSEL-001 to AGENTSEL-011 on the mock agents.
- [ ] `live` The real-CLI lane under `agent.realCli`: hook behaviour, the real harness end to end (`e2e-agent`), golden capture and the MCP live check credit AGENT-003 and AGENT-008; the pinned agents' token helper test credits TTOKEN-006 and TTOKEN-010 ([turn tokens](../gateway/turn-tokens.md)).
- [ ] `delete` The old steps agentsDescribe, model, handoff, unsigned, failedControl, signIn, usageLimit, mockAgents and style and the checks provider-sign-in, usage-limit, runtime-copy, style-writer, smoke-install-agent, smoke-native-downloads, e2e-agent, live-check, pinned-agents, golden capture and hook behaviour, with their receipts.
