# Kiro signs in with its own login, and the setup card follows the chat

## User intent

A person who uses Kiro signs in the way Kiro's own CLI does, with
`kiro-cli login`. An API key is for Kiro teams and pro accounts, and stays
available as the second way in. The card above the composer that asks for
setup is for the agent the chat runs next in the desktop window, and the
person can close it
(nessa-agent#2040, from dogfooding on 2026-12-08).

- `kiro-cli` 2.36.0 keeps its login session in its own data folder.
  `kiro-cli whoami --format json` exits 0 with an account when signed in, and
  exits 1 with `{"account":null}` when signed out. It also exits 1 for its own
  failures, so the exit code alone is not the answer.
- `kiro-cli` 3.10 (reported by a downstream install, 2026-12-12) prints
  `{"accountType": ..., "email": ...}` on its first line when signed in,
  followed by a human-readable `Profile:` block, and names no `account`.
- Kiro runs in a private home of its own, so its launch sees no login unless
  the host hands it one.

## Decisions

- The descriptor's `ApiKeyLaunch::own_sign_in` says that a keyed agent runs on
  the login its `terminal_sign_in` command makes when Nessa keeps no key for
  it. `agents.listDetails` publishes it as `ownSignIn`. The gateway's vendor part
  (`crates/nessa-gateway-machines/src/agents/infrastructure/vendors/kiro.rs`) owns how
  to ask that login; the SDK Kiro binding (`own_login`) owns the environment it is
  asked in and where it lives. A test on each side pairs it with the descriptor
  flag in both directions.
- A kept key is read first, and when one exists the login is not asked about.
  When there is no key, readiness and a cold launch both run the same keyed
  observation (`CurrentAgentResolver::observe_keyed`), so they cannot disagree.
- A launch on the login keeps Kiro's private home. The person's Kiro data
  folder is linked to the place in that home where `kiro-cli` reads its data,
  and nothing else from the real home is handed over. Where that folder is
  under an environment has one owner, the SDK Kiro binding's `data_folder`:
  the host finds the login with it, and the launch places the link with it.
  The link needs a symbolic link, so only Unix hosts offer the login. A launch
  for a registered account never gets the person's default login.
- A link that cannot be made in a fresh private home fails the start with a
  named cause, instead of Kiro starting with no sign-in and refusing as signed
  out while readiness says it is signed in (nessa-agent#2050). The cause is
  `AgentError::Configuration`, so the start is not retried by itself (gate 16:
  the least behaviour that tells the truth). How a start refuses, and what it
  leaves behind, is owned by
  [Start an agent in a private home](../../../docs/state/services/sdk/private-start.md).
- Only a local launch is handed the login. A Kiro placed on another host (a
  sandbox or a team environment) gets the key Nessa keeps, or no sign-in; it
  is not handed the person's login folder.
- **Sign in** on the Kiro card opens the descriptor's `kiro-cli login` in Terminal, as
  every agent's terminal sign-in does, so it runs the `kiro-cli` on the
  person's shell path. Running the copy Nessa manages instead is shared work
  for every agent (nessa-agent#2053).
- Keyed agents keep their own observation instead of joining the fixed
  agents' `sign_ins()` registry: their key comes from Nessa's store and their
  readiness also chooses the launch, which `LocalAgentProbe` does not. The own
  login is therefore registered next to the keyed agents, with no sign-in
  version, as keyed keys already have none.
- A keyed agent's binding is built with its key or its login, so each open
  records that sign-in with the same launch records Claude's starts use, and a
  share's billing reads it while the process runs.
- In the desktop window, the setup card shown for a refused message is for
  the agent of the chat's next model (`selectNextModel`). If that is still the
  refused agent, the card stays in recovery mode. For any other agent the card
  shows only while that agent still needs setup. In the panel a refused tab
  keeps its model (choosing another opens a new tab), so its card stays the
  refused agent's.
- **Close** hides the card in this view until the card's agent or the refused
  message changes. It changes nothing on the gateway (gate 16: the least
  behaviour that tells the truth).

## Requirements

- **KIROSI-001**: With no key kept, Kiro's sign-in is what `kiro-cli whoami --format json` answers, asked of the Kiro Nessa would launch, under its launch environment as Kiro is asked about its login (`login_environment`: the person's `HOME` and data folder, none of the Kiro settings a launch replaces, and no self-update). The reply is the whole output as one JSON object, or else its first non-blank line (kiro-cli 3.10 prints the object on the first line and a human-readable `Profile:` block after it). Exit 0 with a non-null `account`, or with no `account` and an `accountType` that is not blank (3.x names no `account`), is signed in. Exit 1 with `{"account":null}` is signed out. A program that is not there is a question not asked. Any other exit, output, timeout or spawn failure is unanswered, never a no. Output still held open after Kiro exits means a process of the probe still runs: its cleanup is unconfirmed, and no further probe of Kiro is admitted until Nessa restarts, so Kiro's own login reads as unanswered (a kept key still signs it in), as a managed probe whose cleanup is unconfirmed already does.
  Required scenarios: signed-in, signed-in-on-3-x, signed-out, failed, malformed, missing-program, login-environment, held-output
- **KIROSI-002**: A keyed observation uses a kept key first, and only then the agent's own login. A login launch is built without the key variable and is handed the login folder. With neither, the agent needs signing in. A login that cannot be asked (an earlier probe's process may still run, or the install's state is unknown) is unanswered, never signed out.
  Required scenarios: key-wins, login, neither, login-unanswered, cleanup-pending, cleanup-unconfirmed, install-unknown
- **KIROSI-003**: A Kiro process handed a login folder sees it at the place in its private home where `kiro-cli` reads its data. A process handed none gets no link. When the link cannot be made, the start fails with the cause "Kiro's login folder could not be linked into its private home", no Kiro process is spawned, and the private home is released.
  Required scenarios: linked, none, link-refused
- **KIROSI-004**: Setup for an agent that runs on its own login, when it needs signing in, offers **Sign in** first (the host's terminal sign-in), and the key form beneath it only after a quiet **Use an API key instead** is chosen; where the host cannot open the sign-in, the key form shows directly. An agent that signs in only with a key still shows only the key form.
  Required scenarios: own-login, no-terminal, key-only
- **KIROSI-005**: After a refused message in the desktop window, the setup card is for the agent of the chat's next model. Switching to a ready agent removes it, and switching back brings it back.
  Required scenarios: same-agent, switched-ready, switched-back, refused-next
- **KIROSI-006**: **Close**, an icon-only ✕ to the right of **Retry**, hides the setup card. A different agent, or a new refused message, brings a card back. In the panel the card is the refused agent's until the person picks another model in that chat; then it is that model's agent's.
  Required scenarios: close, other-agent, panel
- **KIROSI-007**: A chat's agent running on its owner's own login is billed as the owner's subscription while that process runs, even once a key is saved; a teammate's use of a share is judged by that. Parked, it is judged by what its next start would read.
  Required scenarios: recorded, opened, billed

## Plan

- [x] `descriptor` `own_sign_in` on `ApiKeyLaunch`, published as `ownSignIn`.
- [x] `probe` Kiro vendor part: whoami answer table, login folder; registry paired with the descriptor.
- [x] `observe` Keyed observation: key, then own login; login launch without key, with folder.
- [x] `sdk-link` Kiro binding links a handed login folder into its private home.
- [x] `link-refused` A link that cannot be made fails the start with a named cause (nessa-agent#2050).
- [x] `billing` A keyed agent's opens record the sign-in its binding carries.
- [x] `setup-card` Sign in first for own-login agents, key form behind Use an API key instead; Close; in the desktop window, follows the next model's agent.

## Verification

- KIROSI-001: `spec_kirosi_001_*` in `crates/nessa-gateway-machines/tests/agents/kiro.rs`, `spec_kirosi_002_login` in `crates/nessa-server/tests/composition/current_agent.rs`, whose Kiro refuses to answer outside its login environment (no eval story: the eval world runs Kiro as a configured agent, which is never asked `whoami`), and `spec_kirosi_001_login_environment` in `crates/nessa-acp/tests/acp/vendors/kiro/sessions/launch.rs`.
- KIROSI-002: `spec_kirosi_002_*` in `crates/nessa-server/tests/composition/current_agent.rs`.
- KIROSI-003: `spec_kirosi_003_*` in `crates/nessa-acp/tests/acp/vendors/kiro/sessions/launch.rs`; the start order and its refusal are the model `PrivateStart.tla` on [Start an agent in a private home](../../../docs/state/services/sdk/private-start.md), `spec_kirosi_003_link_refused_by_the_kiro_binding` in `crates/nessa-acp/tests/acp/contracts/configuration.rs`, and `a_refused_build_spawns_nothing_and_releases_its_home` in `crates/nessa-acp/tests/acp/process.rs`. No eval story: the eval world runs Kiro as a configured agent with a key, which is never handed a login folder.
- KIROSI-004, KIROSI-006: `[KIROSI-004|test|...]`, `[KIROSI-006|test|...]` in `src/onboarding/ui/selected-agent-setup.test.tsx`; the panel's `[KIROSI-006|test|panel]` in `src/conversation/ui/conversation-notification.test.ts`.
- KIROSI-005: `[KIROSI-005|test|...]` in `src/desktop/workspace/ui/send-failure.test.tsx` and `src/onboarding/ui/selected-agent-setup.test.tsx`.
- KIROSI-007: `spec_kirosi_007_recorded` and `spec_kirosi_007_opened` in `crates/nessa-gateway-machines/tests/agents/launched_provider.rs`, `spec_kirosi_007_billed` in `crates/nessa-server/tests/composition/local_auth.rs`.
- Live, 2026-12-08: `kiro-cli` 2.36.0 `whoami --format json`, run in the real home and in a private home with only the data folder linked, answered signed out in both (exit 1, `{"account":null}`), and the real folder was intact after the private home was removed. The signed-in answer was not checked live: nobody was signed in on that machine.
