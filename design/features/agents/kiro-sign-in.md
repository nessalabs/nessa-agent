# Kiro signs in with its own login, and the setup card follows the chat

## User intent

A person who uses Kiro signs in the way Kiro's own CLI does, with
`kiro-cli login`. An API key is for Kiro teams and pro accounts, and stays
available as the second way in. The card above the composer that asks for
setup is for the agent the chat runs next, and the person can close it
(nessa-agent#2040, from dogfooding on 2026-12-08).

- `kiro-cli` 2.36.0 keeps its login session in its own data folder.
  `kiro-cli whoami --format json` exits 0 with an account when signed in, and
  exits 1 with `{"account":null}` when signed out. It also exits 1 for its own
  failures, so the exit code alone is not the answer.
- Kiro runs in a private home of its own, so its launch sees no login unless
  the host hands it one.

## Decisions

- The descriptor's `ApiKeyLaunch::own_sign_in` says that a keyed agent runs on
  the login its `terminal_sign_in` command makes when Nessa keeps no key for
  it. `agents.describe` publishes it as `ownSignIn`. The gateway's vendor part
  (`crates/nessa-gateway/src/agents/infrastructure/vendors/kiro.rs`) owns how
  to ask that login and where it lives. A test pairs the vendor part with the
  descriptor flag in both directions.
- A kept key is read first, and when one exists the login is not asked about.
  When there is no key, readiness and a cold launch both run the same keyed
  observation (`CurrentAgentResolver::observe_keyed`), so they cannot disagree.
- A launch on the login keeps Kiro's private home. The person's Kiro data
  folder is linked to the place in that home where `kiro-cli` reads its data,
  and nothing else from the real home is handed over.
- The setup card shown for a refused message is for the agent of the chat's
  next model (`selectNextModel`). If that is still the refused agent, the card
  stays in recovery mode. For any other agent the card shows only while that
  agent still needs setup.
- **Close** hides the card in this view until the card's agent or the refused
  message changes. It changes nothing on the gateway (gate 16: the least
  behaviour that tells the truth).

## Requirements

- **KIROSI-001**: With no key kept, Kiro's sign-in is what `kiro-cli whoami --format json` answers, asked through the launch Nessa would start. Exit 0 with a non-null account is signed in. Exit 1 with `{"account":null}` is signed out. A program that is not there is a question not asked. Any other exit, output, timeout or spawn failure is unanswered, never a no.
  Required scenarios: signed-in, signed-out, failed, malformed, missing-program
- **KIROSI-002**: A keyed observation uses a kept key first, and only then the agent's own login. A login launch is built without the key variable and is handed the login folder. With neither, the agent needs signing in.
  Required scenarios: key-wins, login, neither, login-unanswered
- **KIROSI-003**: A Kiro process handed a login folder sees it at the place in its private home where `kiro-cli` reads its data. A process handed none gets no link.
  Required scenarios: linked, none
- **KIROSI-004**: Setup for an agent that runs on its own login, when it needs signing in, offers **Sign in** first (the host's terminal sign-in) and the key form beneath it. An agent that signs in only with a key still shows only the key form.
  Required scenarios: own-login, key-only
- **KIROSI-005**: After a refused message, the setup card is for the agent of the chat's next model. Switching to a ready agent removes it, and switching back brings it back.
  Required scenarios: same-agent, switched-ready, switched-back
- **KIROSI-006**: **Close**, to the right of **Retry**, hides the setup card. A different agent brings a card back.
  Required scenarios: close, other-agent

## Plan

- [x] `descriptor` `own_sign_in` on `ApiKeyLaunch`, published as `ownSignIn`.
- [x] `probe` Kiro vendor part: whoami answer table, login folder; registry paired with the descriptor.
- [x] `observe` Keyed observation: key, then own login; login launch without key, with folder.
- [x] `sdk-link` Kiro binding links a handed login folder into its private home.
- [x] `setup-card` Sign in first for own-login agents, key form beneath; Close; follows the next model's agent.

## Verification

- KIROSI-001: `spec_kirosi_001_*` in `crates/nessa-gateway/tests/agents/kiro.rs`.
- KIROSI-002: `spec_kirosi_002_*` in `crates/nessa-server/tests/composition/current_agent.rs`.
- KIROSI-003: `spec_kirosi_003_*` in `crates/nessa-sdk/tests/infrastructure/acp/vendors/kiro/sessions/launch.rs`.
- KIROSI-004, KIROSI-006: `[KIROSI-004|test|...]`, `[KIROSI-006|test|...]` in `src/onboarding/ui/selected-agent-setup.test.tsx`.
- KIROSI-005: `[KIROSI-005|test|...]` in `src/desktop/workspace/ui/send-failure.test.tsx`.
