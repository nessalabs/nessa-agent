# Team turns: the profile's agent and model, and who pays

## User intent

A person sends a message in a team chat. The turn runs on the agent and model
of the chat's profile, whatever the chat was made on, and the turn records
once, when it starts, who it ran for and whose model key pays: the owning team
when it has a key for the agent's provider, else the organization. An admin
who adds or removes a key changes who pays for the next turn, never for one
already running or already recorded. Everyone reading the chat sees each
turn's facts on its message.

The model is TeamProfile (`docs/state/services/gateway/team-profile.md`): the
session runs the profile's agent and model when a turn starts, and nothing
moves it while the turn runs. The payer rule is MACC-005
(`design/features/gateway/model-accounts.md`). The contract is
`docs/design/logical-gateway/enterprise-contracts.md` §1.4, §2.2, §2.3 and §10.

## Requirements

- **TTURN-001** [model]: Before a person's (or an agent's) team message is admitted, the leader moves the chat to its profile's agent (`switchAgent`) or model (`setModel` on the same agent), as the sender, under a request id derived from the turn, the chat's agent and model, and the profile's. It does so only while the chat holds no work and has no mode change, model change or agent switch pending, checked under the chat's lock, after a restored chat's history is prepared, and inside the caller's admission. Moving the chat is best effort: a failure is logged and the turn runs on what the chat runs, which its record names. A turn admitted while the chat is busy, or by a scheduled send that holds the chat's lock, runs on the agent and model the chat runs, and its record names those. A person's own `setModel` or `switchAgent` in a team chat is refused `profile_not_usable` by the Cedar rule `team_chat.runtime_from_profile` (action `conversation.choose_runtime`), so nothing else moves the chat's model while a turn runs.
  Model rules: gateway-team-profile#ModelFixedPerTurn
  Required scenarios: a-turn-starts-only-on-its-profiles-agent-and-model
- **TTURN-002**: Admission writes `TeamTurnFacts` into the turn record before the chat is marked as owing work, from the chat's owner and profile read again with owner moves held (`OwnerMoves::steady`) until the record is saved, so a transfer lands before the read or after the save, never between: the owning team, the payer (`model_accounts::payer` for the provider of the agent the chat runs), the accounts (the organization, the owning team unless the organization owns the chat, the person), the initiator, how the turn arrived, the profile and its revision, and the agent and model the chat runs. With no key for the provider on the team or the organization the turn is refused `model_account_missing` and nothing is saved.
  Required scenarios: a-team-turn-is-paid-by-its-team-then-the-organization, the-facts-name-the-profile-the-owner-and-the-initiator
- **TTURN-003**: A retry of a message the agent already has carries the facts its live record holds, and a successor turn its predecessor's (§10); neither reads the accounts again.
  Required scenarios: successor-keeps-its-facts
- **TTURN-004**: Every message of a team turn carries `turnFacts` (initiator, owning group, payer kind, id and fallback, profile and revision), read from the turn record by the projection through the one codec, `TurnFactsRecord`.
  Required scenarios: a-team-turn-shows-the-facts-its-record-fixed

## Plan

- [x] `model` TeamProfile gains the chat's session, `Align` (idle only), a start guard and a control where people change the session.
- [x] `codec` `TurnFactsRecord` in `nessa-agent-launch::protocol`; `TeamTurnFacts` keeps the typed checks.
- [x] `admission` `TeamTurnStart::facts`; the submission's gate and the alignment before it.
- [x] `wire` `ConversationMessage.turnFacts` and `model_account_missing` move out of `pending-wire.json`; `runEpoch` leaves `ConversationTurnFacts` (no record holds it).
- [x] `eval` `verification/eval/enterprise/stories/team-payer-fixed.ts` replaces `payerFixed`.
- [x] `egress` Mint turn tokens from the facts for sandboxed turns (`design/features/gateway/turn-tokens.md`); local turns through the egress follow in P2-5a PR 2c-2b.

## Adversarial review

Round 1 (independent reviewer). The structural cause: alignment ran as a
second, person-facing command beside the turn's admission, with its own
admission, lock, timing and replay, and the gate then refused or looped when
the two disagreed. Fixed: alignment runs inside the caller's admission, only
while the chat holds no work (checked under the chat's lock, so it never moves
a running turn's model), its request id names where the chat came from, and
the turn's record names the agent and model the chat really runs, so a busy or
scheduled turn is admitted rather than refused. The facts are fixed before the
chat is marked as owing work, and a retry takes them from the agent's live
record, the one the SDK compares, not from a committed read. Apps' messages do
not align (they open no agent). Kept: an unreadable origin refuses a team
message (`temporarily_unavailable`, nothing saved), since its facts need the
origin kind.

Round 2 (same reviewer). Alignment still ran ahead of the submission's own
recoveries (a stuck agent's uncertain model change, a pending mode change, a
restored chat's deferred history), and refused the message when it failed. The
same cause as round 1: alignment acted as if it owned the turn. Fixed:
alignment is best effort, skips whenever a change is pending or the chat holds
work, prepares a restored chat first, and logs a failure; the facts read the
chat's agent and model again after alignment, so they name what the turn runs.
The stress step removes its own profile and the team's key when it ends. Left
for PR 2c-2: a steer gets fresh facts; the egress token will be minted from the
run's facts.

Round 3 (Codex, head f6680fa). Three findings, one cause shared by the
first two: a check that held only for the moment it looked. The model-choice
refusal was a Rust verdict beside the Cedar decision; it is now the Cedar
rule `team_chat.runtime_from_profile`, fed the fact that the gateway binds
team chats to profiles. The facts used the owner read before the agent
opened, so a transfer in between saved team A's payer on team B's chat; the
owner is now read again with owner moves held until the save (model:
`Resolve`, `FactsNameOwnerAtSave`, probe "Save the turn's facts with the
owner read before the agent opened"). The stress step sent its messages
through the client; it now types them into the window's composer, and the
refused one is shown not sent.

## Verification

- `spec_tturn_001_a_turn_starts_only_on_its_profiles_agent_and_model`, `spec_tturn_002_a_team_turn_is_paid_by_its_team_then_the_organization`, `spec_tturn_002_the_facts_name_the_profile_the_owner_and_the_initiator` in `crates/nessa-conversation/tests/conversation/team_turn.rs`.
- `spec_tturn_003_successor_keeps_its_facts` in `crates/nessa-conversation/tests/conversation/team_turn.rs`.
- `spec_tturn_004_a_team_turn_shows_the_facts_its_record_fixed` in `crates/nessa-projection/tests/projection.rs`.
- Model `gateway-team-profile` with probes in `scripts/state-docs/probes/team-profile.mjs`.
- `spec_tturn_001_a_person_chooses_no_runtime_in_a_team_chat` in `crates/nessa-conversation-stores/tests/conversation/profiles_policy.rs`.
- Eval story `verification/eval/enterprise/stories/team-payer-fixed.ts` (messages typed into the window).
