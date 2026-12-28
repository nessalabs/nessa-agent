# Codebase structure

The repository rules live in [AGENTS.md](../AGENTS.md) and the
[coding standards](../CODING_STANDARDS.md). This guide maps those dependency and
ownership rules to Nessa's current modules and changes as the codebase grows.

The [system state atlas](state/README.md) organizes lifecycle reading models by
system, service, feature, and flow. Its Markdown lives in this repository;
the local website that renders it is a separate service.

To keep ownership maps easy to scan and avoid merge conflicts on one file, the
structure guide is split by area under `docs/structure/`. Add or update module
ownership notes in the matching area page below.

| Area | Page | Covers |
| --- | --- | --- |
| Foundations | [structure/foundations.md](structure/foundations.md) | Organization rules, current and target shape, structural absences, core boundaries, and dependency composition. |
| Desktop host & frontend | [structure/desktop.md](structure/desktop.md) | Host/shell seam rules, failure-first host checklist, frontend specifics, send diagnostics clipboard wiring, and provider auth recovery. |
| Conversation & live docs | [structure/conversation.md](structure/conversation.md) | Gateway conversation ownership, attachments and uploads, background tasks, live documents, and externally shared documents. |
| Agents & runtime catalog | [structure/agents.md](structure/agents.md) | Agent SDK foundation, runtime warm-up, readiness, runtimes and catalog, telemetry and turn origins, and agent thread tools. |
| Identity, pairing & vault | [structure/auth-and-pairing.md](structure/auth-and-pairing.md) | Identity and access library, browser sessions, native device foreign adapter, and reusable local vault. |
| Gateway providers & work | [structure/gateway.md](structure/gateway.md) | Issue provider discovery, GitHub MCP provider and shared crates, outbound/inbound webhooks, following changes, and issues. |
| Storage & backup | [structure/storage-and-backup.md](structure/storage-and-backup.md) | Export cut, backup/deletion inventory, and encrypted cloud copies. |
| Enterprise & cloud | [structure/enterprise-and-cloud.md](structure/enterprise-and-cloud.md) | Cloud development prep, Nessa Cloud formats, publishing pages, channel workspaces, collaborative app building, cloud machine keys, and remote threads. |
| Tooling, MCP & protocol | [structure/tooling-and-protocol.md](structure/tooling-and-protocol.md) | MCP tools, packaged gateway lifecycle, app updater, dependency guard, CLI surface, product wire/contracts, TS/device clients, and CI/process test harnesses. |
| Testing conventions | [structure/testing.md](structure/testing.md) | Canonical `support/` test builders, table-driven vs `macro_rules!` generators, running `#[path]`/`include!` tests via `--lib`, and `spec_` / `Required scenarios:` naming. |
