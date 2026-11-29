# Coding agent alpha acceptance

[Issue #1521](https://github.com/nessalabs/nessa-agent/issues/1521) requires
both deterministic stress coverage and a separate, authorized real-provider
run. A scripted provider response does not count toward live acceptance.

## Deterministic browser stress

The `providerConversation` step creates a conversation in the desktop window
with the selected model, waits for its first completed reply, then sends a
tool request. Codex and Claude request a review and complete that same tool
after the person clicks Allow once. The OpenCode fixture emits a read in plan
mode and sends no ACP permission request. The browser check verifies that the
read settles without a human answer and leaves no open review; it does not
observe whether a review appeared transiently. The completed tool must appear
in its own transcript turn, and the fixture must report the native session ID
from the first reply. The window reopens the original conversation after the test gateway restarts.
The gateway must retain the earlier turns and the ACP fixture must report the
same native session ID from `session/resume`, not from a fresh session.

The full default stress run includes Claude. Codex and OpenCode run the same
step on isolated gateways, so OpenCode's text-only model does not change the
image capability under test in the full suite. With the gateway built
(`cargo build -p nessa-server --bin nessa`) and the pinned Playwright browsers
installed, run the focused case for all three from the repository with Bash 4
or newer:

```bash
(
set -euo pipefail
mapfile -t zero < <(node --input-type=module -e "import { KNOBS } from './verification/desktop/scripts/lib/stress-plan.mjs'; for (const k of Object.keys(KNOBS)) if (k !== 'seed' && k !== 'providerConversations') console.log('--' + k + '\n0')")
for agent in claude codex opencode; do
  access=ask-only
  if [[ "$agent" == claude ]]; then access=full; fi
  node verification/desktop/scripts/conversation-stress.mjs \
    --agent "$agent" --accessScenario "$access" --only providerConversation \
    --engine chromium,webkit --channel bundled "${zero[@]}" \
    --providerConversations 1
done
)
```

Raise `--providerConversations` to repeat the case on fresh conversations.
Add `--evidence <private-directory>` with a separate directory per provider
to retain scripted ACP frames, the UI review acknowledgement, and failed-step
views. The OpenCode fixture uses a non-secret placeholder; it cannot call Zen.

## Opt-in live procedure

Use an authorized test account and an isolated Nessa profile on a Mac with
the candidate native app. Use a disposable workspace and no real project
files. Record the candidate commit and built app revision, the installed
runtime revision, and a result for each step. Don't publish account names,
login URLs, credentials, or raw provider logs.

1. Download the provider from the Nessa app or provision it with the Nessa
   installer. Open the provider's setup card from a new conversation. Use
   **Sign in** for Codex and Claude, or save the authorized Zen key for
   OpenCode. Accept only **Ready**, not a successful login launch. OpenCode is
   not a choice in the first-run onboarding picker.
2. In the new conversation, keep Ask enabled and send: `Remember the marker
   NESSA-1521-<agent>-<run>. Reply with that marker only and use no tools.`
   Record the displayed assistant reply and completed turn.
3. Request one harmless operation that requires an explicit one-time review.
   For Claude, ask it to write a distinct marker file in the disposable
   workspace with its shell tool. For Codex, ask it to write the marker to a
   dedicated scratch directory outside the conversation workspace and OS temp
   roots, where its sandbox must request escalation. Check the card names the
   intended path and approve once. Require a completed tool row and verify the
   marker file. An automatic allow, or a tool refusal with no card, is not a
   pass. OpenCode's fixed plan policy denies shell, writes and MCP calls and
   allows ordinary reads without asking. Record its approval step as blocked;
   an allowed scratch read may still be recorded separately.
4. Close the window and reopen the existing conversation from the sidebar in
   the same profile. To qualify a cold reopen, also restart the owning gateway
   through its supported service control and wait for it to become ready;
   closing the window alone keeps the gateway alive. Require earlier history to
   appear, then ask it to repeat the marker from the first message **without
   including the marker in the follow-up**. Record a completed reply with the
   correct marker on the original conversation ID. A replacement conversation,
   a direct vendor CLI run, or a browser-only fixture cannot qualify.

## Cloud evidence

`nessa install-agent NAME` at
`c9b2ace1aec5dbc73e610c0aa81a1b96a8558011` installed all three pinned runtimes
in isolated Linux x86-64 namespaces. The first command returned
`downloaded:true` and retained Started → Verified → Installed; the second
returned `downloaded:false`. This qualifies the product CLI installer, not a
signed-in app conversation.

In an isolated Linux namespace the product gateway also started with
`nessa server --provision-local --runtime DIR` and source-matched debug runtime
resources. The catalog listed all three, the install offers reported
`installed:true`, and `GET /onboarding/agents` reported
`needs-authentication` for each. The public Zen model catalog returned HTTP
200 and included MiniMax M3; no authenticated generation was attempted.

| Provider | Linux install | Live conversation gate |
| --- | --- | --- |
| Codex | Passed, `0.154.0-linux-x64` | Blocked: authorized Codex account and native sign-in needed. |
| Claude | Passed, `0.3.257` | Blocked: authorized Claude account and native sign-in needed. |
| OpenCode | Passed, `1.18.31` | Blocked: authorized Zen key needed for a live turn; the shipped fixed plan profile also cannot exercise explicit approval. |
