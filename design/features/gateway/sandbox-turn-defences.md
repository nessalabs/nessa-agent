# Per-turn sandbox defences against planted agent config

## User intent

A turn in a shared team sandbox runs under an isolated turn user with fresh
agent, shell, and git configuration so nothing planted by an earlier turn
(agent settings hooks, `.bashrc`/`.profile`, repo git hooks, `core.hooksPath`,
global git config, or runner-owned files) executes in a subsequent turn.

Sources:
- [Each per-turn sandbox defence is needed](../../../docs/state/services/gateway/sandbox-turn-defences.md)

## Requirements

- **SBXDEF-001**: A turn in a root-isolated sandbox cannot write runner-owned files; agent settings hooks, shell startup files, git hooks, and `core.hooksPath` planted by one turn are absent or neutralized in the next turn (running under an isolated turn UID) so none of them execute during shell start or `git checkout`, while running the same `git checkout` outside the sandbox does trigger the planted hook (`docs/state/services/gateway/sandbox-turn-defences.md`).
  Required scenarios: sandbox-teammate-plants-agent-config

## Plan

- [x] `eval` `verification/eval/enterprise/stories/sandbox-teammate-plants-config.ts` replaces `teammatePlantsAgentConfig.mjs`.

## Verification

- `verification/eval/enterprise/stories/sandbox-teammate-plants-config.ts`
