# Experiments

## User intent

A person says what to make better. Agents try one change at a time, measure
each, and keep only what helps, and the person sees everything as it happens.
It is a plugin Nessa ships, made only from what any plugin has.

Sources:

- [Plugin records](../gateway/plugin-records.md), [references](app-references.md),
  [plugins](../gateway/plugins.md)
- [Plugin rights and the client (#2582)](https://github.com/nessalabs/nessa-agent/issues/2582)
- The plugin's source and its own tests are in
  [nessa-extensions](https://github.com/nessalabs/nessa-extensions/tree/main/extensions/experiments/plugin)

## Decisions

- One experiment is one lead chat and the helpers it starts, all in the plugin's
  own project. So the page can list, tell and stop each of them with the
  permissions any plugin may ask for.
- The lead is given the goal at once, so it reads and asks while the person picks
  the helpers and the limits. It changes and measures nothing before the plan is
  approved.
- The page keeps the limits. A turn that a report starts can't hand out work or
  stop another agent, so the page stops them and asks the lead to go on. It can
  only do so while it is open in some window, and it says so. Rejected: a loop in
  the gateway for one plugin.
- Money is what the agents report a run cost. A plugin is not told what a chat
  cost, and a subscription has no price per chat.
- Before and after is a small piece of HTML the agent writes. It runs in a frame
  inside the plugin's frame, with scripts and nothing else.

## Requirements

- **EXPERIMENTS-001**: Experiments is listed under Made by Nessa. A goal makes a chat whose agent is told it. The agent's questions are shown to answer, its plan is a document of that chat that opens as an artifact, to approve or change, and nothing is asked to be measured before that. Then what the agents write shows as it is written: who works, each run and why it was kept, and before and after. An experiment opens in a tab of its own. The lead's chat opens from the page.
  Required scenarios: ships-with-nessa, goal-to-stopped-experiment
- **EXPERIMENTS-002**: Stopping an experiment stops the lead and every helper that has a chat, and says it is over. A run under way then has no score.
  Required scenarios: stops-every-agent

## Verification

- EXPERIMENTS-001: `spec_plugin_018_*` in
  `crates/nessa-app-package/tests/shipped.rs` (ships-with-nessa),
  `verification/eval/desktop/stories/experiments-flow.ts`.
- EXPERIMENTS-002: `verification/eval/desktop/stories/experiments-flow.ts`.
- The page's own rules (limits, pausing, luck, one message for each step) are
  tested in nessa-extensions, `extensions/experiments/plugin/*.test.ts`.
