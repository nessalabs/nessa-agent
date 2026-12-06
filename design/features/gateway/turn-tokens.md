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

## Plan

- [x] `signer` Mint with `DeploymentSigner::sign(TURN_TOKENS, ..)`; the egress checks with the public row.
- [x] `mint` `TeamTurnTokens` over `RunningTurnFacts` in `composition/sandboxes.rs`.
- [x] `run-bound` `RunTable::bind`, sent with launch, adopt and tick; `LeaseTurnHook` binds when a turn starts.
- [x] `listener` `NESSA_EGRESS_WORKLOAD_LISTEN` mTLS listener; `NESSA_MODEL_EGRESS_URL` gives the runner its egress.
- [x] `stress` `sandboxEgress` runs a real sandboxed team turn through the egress, then shows the turn's token refused without a certificate and on the loopback listener.
- [ ] Local turns through the egress, revoke at turn end, `budgetExhausted` (P2-5a PR 2c-2b).

## Adversarial review

Round 1 (Codex, head 5029e4e). One finding: the agent caches its credential (Claude for `CLAUDE_CODE_API_KEY_HELPER_TTL_MS`), so a token minted for one turn could pay for the next turn on the same run, recorded against the first turn's initiator. The structural cause: the token check held only for the moment it was minted; nothing ended it when the run moved to another turn. Fixed where the binding is owned: the run table revokes the turn a run leaves and holds the run's input until the egress confirms it (TTOKEN-007). Today a sandboxed team turn is its own launch (the stress run shows a restored session per turn), so the agent's cache does not outlive a turn there; the hold covers a run that serves several turns.

## Verification

- `spec_ttoken_001_a_running_team_turn_gets_a_token_naming_its_sandbox` in `crates/nessa-gateway/tests/sandbox_runner/hub.rs`.
- `spec_ttoken_002_the_run_learns_its_turn_on_launch_adopt_and_after_a_refused_send` and the exhaustive table walk (`BoundReachesRunner`) in `crates/nessa-sandbox/tests/run_table.rs`.
- `spec_ttoken_003_*`, `spec_ttoken_004_*` in `crates/nessa-model-egress/tests/workload_tls.rs`.
- `spec_ttoken_005_turn_tokens_are_checked_with_the_deployment_signers_public_row` in `crates/nessa-server/src/composition/stores/secrets.rs`.
- `spec_ttoken_007_the_next_turn_reaches_the_sandbox_only_after_the_last_turn_is_revoked` and the exhaustive table walk (`NoInputPastAnUnrevokedTurn`, `RevokeRetried`) in `crates/nessa-sandbox/tests/run_table.rs`; with the hold removed the walk fails at `[Launch, Started, Bind, Rebind, Write]`.
- Model `gateway-model-egress` (`TokenTurnBound`, `PayerFromToken`, `EndTurn` revokes).
- `spec_ttoken_006_a_session_on_a_host_names_the_hosts_credential_helper` (a host run with the same events, approvals and close, and the session's `apiKeyHelper`) in `crates/nessa-sdk/tests/infrastructure/acp/contracts/harness_host.rs`; `spec_ttoken_006_a_helper_and_the_runner_name_the_same_socket_under_any_root` in `crates/nessa-sandbox-runner/src/domain/paths.rs`.
- Stress step `sandboxEgress`: a team project made in the sandbox gateway's window, its first message typed there and a second one queued behind it (which calls the model with a token naming its own turn), the sandboxed turn's model call answered 200 through runner, workload certificate and egress, paid with the team's key, and the turn's token then refused without a certificate (no HTTP answer) and on the loopback listener (401). Run locally as root: 5/5 held.
