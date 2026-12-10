# 2109. Agents run from the CLIs installed on the computer, under a catalog of version rules

## Purpose

Nessa runs the agent CLIs the person already has (Claude, Codex, OpenCode,
Kiro, Antigravity) instead of downloading pinned copies, so a CLI the person
configured themselves, such as a Claude that uses Amazon Bedrock, works as they
set it up. Which versions are allowed, and which models and prices exist, come
from one catalog that can change without a new app. This supersedes
[173 — Download native agent runtimes on demand](../done/173-fetch-agent-runtimes.md).

- **Issue:** [2109](https://github.com/nessalabs/nessa-agent/issues/2109)
- **Date:** 2026-12-10
- **Status:** accepted

## Context

ADR 173 chose pinned native downloads and ruled out finding programs on `PATH`
and version ranges. On a computer whose Claude Code runs through Bedrock, Nessa
downloaded its own Claude, which did not carry the person's provider settings,
and readiness counted only a Claude sign-in, so the agent showed as signed out.
The forces: a CLI's provider configuration belongs to the CLI and the person;
vendors ship CLI updates far more often than Nessa ships apps; and a gateway
runs on desktops, SSH hosts and cloud boxes alike, so the answer has to live in
the gateway.

## Decision

The gateway's `HostRuntimes` owns which program each agent runs. It looks, in
order, at an admin's pin, the captured login-shell `PATH`, the process `PATH`
and the catalog's fallback paths; verifies the file and its version against the
current catalog snapshot; publishes one status per agent with a generation; and
admits a spawn only under that status. The launch environment is captured from
the login shell by `HostEnvironment`, single flight, names of credentials only.
Claude and Codex keep their bundled ACP adapters, pointed at the found CLI.
Nessa never downloads or updates an agent CLI in alpha: an outdated one shows
the vendor's own command, Re-check and "Use newer path". `nessa-catalog` owns
one snapshot of runtime rules (and, from P1-C, models and prices), compiled in
as a baseline, tightened by an admin override, and later refreshed from a
signed remote catalog. The product protocol drops `agents.install*`, adds
`agents.runtimeStatus`, `agents.recheckRuntimes` and `agents.setExecutablePath`
(Cedar action `runtime.manage`, an active admin), and every agent answer carries
the `snapshotId` it read and the `gatewayEpoch` of the process that answered.

## Alternatives considered

- **Keep downloading pinned CLIs and copy the person's provider settings into
  them.** Nessa would become a second owner of the CLI's configuration and
  would lag every vendor change to it.
- **Find CLIs on `PATH` with no version rules.** A CLI too old for the bundled
  adapter, or a known-bad version, would fail mid-turn with no explanation.
- **Let Nessa run each vendor's updater.** Modelled (the runtime update page
  keeps the design) and deferred: it needs a maintenance fence around running
  chats and per-install-method writability checks, and alpha does not need it.
- **A separate `runtime.manage` grant.** Every admin action already requires
  an active admin holding `credential.manage`; a new grant would leave existing
  admin credentials without it, and alpha does not migrate credentials.
- **Every agent defined in JSON.** Rejected for the five shipped agents, whose
  differences are behaviour; a plain-ACP data kind behind per-host enablement
  is the later Phase 2.

## Consequences

Easier: a Bedrock or Vertex Claude and a Codex with a custom provider work as
configured; new CLI versions and models need no app release; the app no longer
holds or downloads native agents. Harder: Nessa now depends on what is
installed, so status and refusals must say exactly why an agent cannot run, and
the bands in `catalog/runtimes.json` must be measured and kept current. The
residual window between Nessa verifying a wrapped adapter's CLI and the
adapter's own exec is accepted for alpha. Members can no longer change agent
programs. Watch for: vendors changing version output or provider configuration
faster than the catalog follows, and CLIs that re-exec themselves mid-session.

Phases, state pages and models: [host runtimes](../../../design/features/agents/host-runtimes.md),
[runtime status](../../../design/features/agents/runtime-status.md),
[catalog](../../../design/features/agents/catalog.md),
[agents from the catalog](../../../design/features/agents/pluggable-agent-registry.md),
and `docs/state/services/gateway/agent-runtimes/`.
