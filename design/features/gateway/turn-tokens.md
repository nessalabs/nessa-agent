# Turn tokens: a sandboxed team turn reaches the model only as itself

## User intent

An organization runs a team chat's turns in a sandbox and pays for the model
through its egress, which holds the keys. A turn gets a token that is good
only for that running turn in that sandbox, so a token copied out of the
sandbox, or a sandbox calling the model without its own certificate, gets no
model answer and costs nothing.

The model is ModelEgress (`docs/state/services/gateway/model-egress.md`):
one token per conversation and epoch (`TokenTurnBound`), the payer read from
the token (`PayerFromToken`). The run table's binding of a run to its turn is
checked by the exhaustive run-table test (every sequence of the table's steps
up to its depth). The contract is
`docs/design/logical-gateway/enterprise-contracts.md` §2.1.1 and §8.

## Requirements

- **TTOKEN-001**: The leader mints a turn token for a sandbox only for the turn its run is bound to and only while that turn runs: the running invocation's execution id must match, its `TeamTurnFacts` decode, the provider asked for is the facts' agent's provider (`model_account_missing` otherwise), and the run's epoch is the current term. The token names the sandbox's workload name, `<name>.sandboxes.<deployment>.nessa.internal`.
  Required scenarios: a-running-team-turn-gets-a-token-naming-its-sandbox
- **TTOKEN-002**: The run table owns which turn a run serves. A turn starting in a sandboxed chat binds its run to the turn's execution id, and the binding reaches the runner with the launch, on every adopt, and on the next tick after a refused send.
  Required scenarios: the-run-learns-its-turn-on-launch-adopt-and-after-a-refused-send
- **TTOKEN-003**: A sandbox reaches the egress only on its mTLS workload listener, with a certificate issued by the deployment's sandbox root; the peer is the certificate's one DNS name and must be a sandbox workload of this deployment, and the token must name that peer. Without a certificate the TLS handshake fails; on the loopback listener a sandbox token is refused 401.
  Required scenarios: a-sandbox-reaches-the-model-only-with-its-own-certificate-and-token, a-peer-is-the-one-sandbox-name-its-certificate-holds
- **TTOKEN-004**: The egress answers sandboxes only as `egress.<deployment>.nessa.internal`, with a server certificate it issues from the sandbox root and renews at half its life; the runner's forwarder trusts only the roots its own certificate chain carries and checks that name.
  Required scenarios: the-egress-answers-only-as-its-own-name
- **TTOKEN-005**: Turn tokens are signed by the deployment signer in the secrets store under the turn-token signing domain, and the egress checks them with that signer's public row.
  Required scenarios: turn-tokens-are-checked-with-the-deployment-signers-public-row
- **TTOKEN-006**: A sandboxed Claude turn asks its runner for its token: the runner sets `NESSA_TOKEN_HELPER` to its helper's path, and the leader's `session/new` names `"$NESSA_TOKEN_HELPER" anthropic` as the session's `apiKeyHelper` (`HarnessHost::model_credential_helper`). A helper finds the runner's socket from the root the runner gave it, however that root is spelled.
  Required scenarios: a-session-on-a-host-names-the-hosts-credential-helper, a-helper-and-the-runner-name-the-same-socket-under-any-root
- **TTOKEN-007** [model]: A token is good only for the turn it was minted for, even while the agent still caches it. When a run is bound to a new turn, the run table asks the egress to revoke the turn it leaves (`TurnRevocations::revoke`) and holds the run's input until that revocation is confirmed, so the next turn's prompt never reaches the agent while the old token still works; a failed revocation is asked again on the next tick. A cached token of the old turn is then refused 401, and the agent's helper asks the runner for the new turn's token.
  Model rules: gateway-model-egress#NoForeignToken
  Required scenarios: the-next-turn-reaches-the-sandbox-only-after-the-last-turn-is-revoked
- **TTOKEN-008**: A local team chat's agent gets a turn's message only after the egress confirmed the previous turn's revocation. The local run's `TurnGate` owns which turn the run is bound to and which revocations are open: a turn starting binds the run and asks to revoke the turn it leaves, the agent's stdin stays shut while any revocation is open, a failed revocation is asked again, and the run's end revokes the bound turn. Stand-in MCP channels are not held.
  Required scenarios: a-local-team-turn-reaches-the-agent-only-after-the-last-turn-is-revoked, a-failed-revoke-is-asked-again-and-the-end-revokes-the-bound-turn
- **TTOKEN-009**: A local team chat's token helper gets a token only for the turn its run is bound to, minted as the `local:local` workload of deployment `local`, from the running invocation's `TeamTurnFacts`; with no bound turn it is refused `no_live_turn`. Only a group-owned chat is run by the local team host.
  Required scenarios: a-local-team-turn-gets-a-token-for-its-own-turn-only
- **TTOKEN-010**: A team chat on a local gateway with no sandbox provider runs its agent here with the gateway's own in-process egress as its model endpoint and the token helper as its credential, never a provider key: the binding's credentials are left behind, while its MCP servers stay the ones the chat's session is offered. The host's native home joins the restoration identity, so a chat saved under another home opens a fresh native session rather than resuming into an empty one. A chat whose agent is open when it moves between a person and a team is opened again before its next message (its reach is recorded on every open), so its next turn runs where its owner now puts it. The team's key pays.
  Required scenarios: a-host-here-keeps-each-sessions-own-servers-and-folder-and-leaves-the-credentials-behind, the-token-helper-runs-this-executable-with-its-provider
- **TTOKEN-011**: Deleting a chat deletes its agent's native session from the home it ran in: the team home local team turns use and the agent's own are asked at once, so the deletion stays within the one exchange budget clients wait for.
  Required scenarios: a-team-chats-session-is-deleted-from-the-team-home, a-persons-session-not-in-the-team-home-is-deleted-from-its-own, a-session-in-neither-home-is-not-listed, both-homes-are-asked-at-once-within-one-exchanges-budget, a-deletion-in-a-context-launches-the-agent-in-that-home
- **TTOKEN-012**: A team turn the egress refuses for budget ends showing `budgetExhausted` (scope, period, period end), whatever failure the agent gave up with, and no other turn shows it. The egress's refusal row is the fact; before it answers the agent 403 it tells the leader, which records the refusal on that turn's session record (once, the first outcome stays) and stops the turn. Model `gateway-budget-exhausted` (`RecordBeforeAnswer`, `KeyByTurn`).
  Required scenarios: the-leader-is-told-before-the-agent-is-answered, a-turn-keeps-its-first-outcome-saved-once, an-outcome-for-an-unknown-turn-records-nothing, a-refused-turn-shows-budget-exhausted-in-place-of-its-own-failure, a-typed-turn-over-its-teams-limit-shows-the-budget-line, a-turn-refused-before-a-restart-is-not-resumed

## Plan

- [x] `signer` Mint with `DeploymentSigner::sign(TURN_TOKENS, ..)`; the egress checks with the public row.
- [x] `mint` `TeamTurnTokens` over `RunningTurnFacts` in `composition/sandboxes.rs`.
- [x] `run-bound` `RunTable::bind`, sent with launch, adopt and tick; `LeaseTurnHook` binds when a turn starts.
- [x] `listener` `NESSA_EGRESS_WORKLOAD_LISTEN` mTLS listener; `NESSA_MODEL_EGRESS_URL` gives the runner its egress.
- [x] `stress` `sandboxEgress` runs a real sandboxed team turn through the egress, then shows the turn's token refused without a certificate and on the loopback listener.
- [x] `local` Local team turns through the in-process egress, token helper socket, `TurnGate` (P2-5a PR 2c-2b).
- [x] `budget` `budgetExhausted` on the turn the egress refused (P2-5a PR 2c-2c); local team turns tell the leader in process, a hosted egress tells nobody yet.
- [ ] `egress-steps` `egressTokenRefused`, `egressLedger`, `egressFailover` stress steps.

## Adversarial review

Round 1 (Codex, head 5029e4e). One finding: the agent caches its credential (Claude for `CLAUDE_CODE_API_KEY_HELPER_TTL_MS`), so a token minted for one turn could pay for the next turn on the same run, recorded against the first turn's initiator. The structural cause: the token check held only for the moment it was minted; nothing ended it when the run moved to another turn. Fixed where the binding is owned: the run table revokes the turn a run leaves and holds the run's input until the egress confirms it (TTOKEN-007). Today a sandboxed team turn is its own launch (the stress run shows a restored session per turn), so the agent's cache does not outlive a turn there; the hold covers a run that serves several turns.

Round 1 (Codex, head a4174c6). Two findings, one cause: the local team route was decided once, at open, from inputs the rest of the system did not see. The native home the host launches in was not in the restoration identity, so a saved chat could resume into an empty home; and a chat moved from a person to a team kept its personal lease when no MCP server open recorded its reach. Fixed where each fact is owned: the host publishes its native home (`HarnessHost::context_environment`) into the identity environment, and the service records a chat's reach on every agent open, so the existing reach-moved reopen catches an ownership move.

Round 2 (Codex, head 42fd61a). Two findings, one cause again: the local team host was given facts the binding already owned and got them from somewhere else. It ran the agent in the gateway's default folder instead of the chat's resolved one, and a chat's deletion asked only the agent's own home, not the team home its session was kept in. Fixed where each fact is owned: the here-launch carries the binding's resolved workspace, and the deletion registry asks the team context too (`BothContexts`), the binding launching its deletion in that home.

Round 3 (Codex, head 87c3d2e). One finding: asking the team home and then the agent's own one after the other doubled the deletion's worst case past the budget the client waits for (`conversationDeleteTimeoutMs`). The cause: the composed operation took a second budget nobody published. Fixed by asking both homes at once, so the published one-exchange budget still bounds it.

TTOKEN-012 round 1 (Codex, head 9e86c53). One finding: a retry of the same outcome after a failed save answered saved from memory without writing it. The cause: the idempotent answer looked at the retained record, not at what storage holds. Fixed in the manager: the same-outcome path flushes retained evidence before it answers (`spec_ttoken_012_a_retry_after_a_failed_save_saves_the_kept_outcome`).

TTOKEN-012 round 2 (Codex, head 8f0fe40). One finding: a page of earlier turns (`conversation.readEarlier`) projected each turn without the saved outcomes, so a refused turn read back showed the agent's sign-in failure. The cause: the outcome is kept beside the turn's record, not on it, so every path that projects a turn on its own has to bring it; `earlier_turns` was the one other such path (the live view rebuilds from the snapshot). Fixed there, and the projection test reads the same refused turn through both paths.

TTOKEN-012 round 3 (Codex, head 6e67c07). One finding: a restart between the saved refusal and the stop's settlement resumed the refused turn, because the owed-turn decision did not read the outcome. Structural review after three rounds: every finding was a reader of how a turn ends (the save answer, a second projection path, recovery) that did not consult the new fact. The places that decide a turn's ending are the projection's per-turn record and `resume_decision`, which both restart recovery and failure retries pass through; both now read `turn_outcomes`, and a turn with a host outcome is declined (settled, never asked again) there. `spec_ttoken_012_a_turn_refused_for_budget_before_a_restart_is_not_resumed` fails without the check.

## Verification

- `spec_ttoken_001_a_running_team_turn_gets_a_token_naming_its_sandbox` in `crates/nessa-gateway/tests/sandbox_runner/hub.rs`.
- `spec_ttoken_002_the_run_learns_its_turn_on_launch_adopt_and_after_a_refused_send` and the exhaustive table walk (`BoundReachesRunner`) in `crates/nessa-sandbox/tests/run_table.rs`.
- `spec_ttoken_003_*`, `spec_ttoken_004_*` in `crates/nessa-model-egress/tests/workload_tls.rs`.
- `spec_ttoken_005_turn_tokens_are_checked_with_the_deployment_signers_public_row` in `crates/nessa-server/src/composition/stores/secrets.rs`.
- `spec_ttoken_007_the_next_turn_reaches_the_sandbox_only_after_the_last_turn_is_revoked` and the exhaustive table walk (`NoInputPastAnUnrevokedTurn`, `RevokeRetried`) in `crates/nessa-sandbox/tests/run_table.rs`; with the hold removed the walk fails at `[Launch, Started, Bind, Rebind, Write]`.
- Model `gateway-model-egress` (`TokenTurnBound`, `PayerFromToken`, `EndTurn` revokes).
- `spec_ttoken_006_a_session_on_a_host_names_the_hosts_credential_helper` (a host run with the same events, approvals and close, and the session's `apiKeyHelper`) in `crates/nessa-sdk/tests/infrastructure/acp/contracts/harness_host.rs`; `spec_ttoken_006_a_helper_and_the_runner_name_the_same_socket_under_any_root` in `crates/nessa-sandbox-runner/src/domain/paths.rs`.
- `spec_ttoken_008_a_local_team_turn_reaches_the_agent_only_after_the_last_turn_is_revoked` (every sequence of the gate's events to depth 6), its negative control `spec_ttoken_008_without_the_hold_the_walk_finds_input_past_an_unrevoked_turn`, and `spec_ttoken_008_a_failed_revoke_is_asked_again_and_the_end_revokes_the_bound_turn` in `crates/nessa-gateway/src/local_team/gate.rs`.
- `spec_ttoken_009_a_local_team_turn_gets_a_token_for_its_own_turn_only` in `crates/nessa-gateway/src/local_team/infrastructure/run.rs` (through the real socket).
- `spec_ttoken_010_a_host_here_keeps_each_sessions_own_servers_and_folder_and_leaves_the_credentials_behind` in `crates/nessa-sdk/tests/infrastructure/acp/contracts/stand_ins.rs`; `spec_ttoken_010_the_token_helper_runs_this_executable_with_its_provider` in `crates/nessa-server/src/composition/local_team.rs`.
- `spec_ttoken_011_*` in `crates/nessa-sdk/tests/application/agent_execution/providers/deletion.rs` and `crates/nessa-sdk/tests/infrastructure/acp/contracts/deletion.rs`.
- Stress step `enterpriseSmoke` (default 1): a team project made in the window, two smoke turns typed there; each model call answered 200 through the stack gateway's in-process egress, paid with the team's key, with a `nt1.` token naming its own turn, the second turn's token not the first's, and the agent's own credential never at the provider; then a personal chat with one turn, whose project moves to the team, reaches the model through the egress on its next turn. Run locally with the other team steps (connectorRefresh, groupAsk, groupChannel, groups, teamProfile, teamConnectorsOnly, teams, teamChatProfile, teammateReach, modelAccountKeys, payerFixed): 16/16 held; after round 2 on its own: 7/7 held.
- Stress step `sandboxEgress`: a team project made in the sandbox gateway's window, its first message typed there and a second one queued behind it (which calls the model with a token naming its own turn), the sandboxed turn's model call answered 200 through runner, workload certificate and egress, paid with the team's key, and the turn's token then refused without a certificate (no HTTP answer) and on the loopback listener (401). Run locally as root: 5/5 held.
