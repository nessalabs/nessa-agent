# Feature: A project's agent and model

## User intent

Saurav, 2026-12-20: the gateway picks an app project's agent and model and
the app can't choose them, but "in the project settings, we should let users
choose the model and agent." Today a project's agent and model are set once,
when it is made, and nothing changes them. The person who may change a
project's settings picks both in the project's settings; an app never can.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| PROJDEF-001 | Whoever may change a project's settings (`ChannelSettings`) can set its agent and model with `projects.setDefaults`. The gateway takes only an agent it offers and a model that agent admits; anything else is refused `invalid_request` and nothing is stored. New chats in the project start on the new pair; chats already made keep theirs. | `spec_projdef_001_*` in `crates/nessa-conversation/tests/conversation/channels/defaults_and_moves.rs` |
| PROJDEF-002 | Each change is audited before it is made (`ChannelDefaults` with before and after, `Requested`), then `Applied` or `Failed`. Setting the pair it already has writes nothing. No project (`default`) has no stored pair and is refused `not_allowed`. | `spec_projdef_002_*` in the same file |
| PROJDEF-003 | An app session can't call `projects.setDefaults`: it is not one of its methods. | No `right` in `protocol/product/manifest.json`, `spec_appright_001_what_is_the_persons_alone_has_no_right` in `crates/nessa-gateway/tests/product/app_session.rs` |
| PROJDEF-004 | Project settings › General shows one Model picker, its models grouped by agent, so picking a model picks its agent too. While a pick is saving the picker shows it; an answer to an older pick is dropped, and a refusal says why. | `src/desktop/workspace/model/project-defaults.test.ts` (BFS), `verification/eval/desktop/stories/project-defaults.ts` |

## Plan

- No new core: one stored pair per project, written under the channel
  switch lock the coordinator switch already takes, so two changes to one
  project are ordered and each audits what it changed from.
- Validity has one authority each: `agents.offers(agent)` and
  `admit_model(agent, model)`, the same checks a conversation's model
  change uses.
- Desktop state is a pure reducer in `src/desktop/workspace/model/project-defaults.ts`:
  `idle | saving(seq) | failed`, an answer whose `seq` is not the newest is
  dropped. Checked by `check-reachable.ts`.
- Bounds: O(1) per change in time and space; the model list shown is the
  agent's own listing, O(models).
