import { withoutTestItems } from "./policy-engine.mjs"
import { maskRustNonCode, normalizedPath } from "./rust-boundaries.mjs"

const ALLOWED_OWNERS = new Set([
  "crates/nessa-telemetry/src/application/run.rs",
  "crates/nessa-local-storage/src/read_workers/mod.rs",
])

const LEGACY_SPAWN_BLOCKING_FILES = new Set([
  "crates/nessa-acp/src/process.rs",
  "crates/nessa-acp/src/sessions/binding.rs",
  "crates/nessa-agent-engine/src/agent_execution/agents/agent.rs",
  "crates/nessa-artifacts/src/infrastructure/files.rs",
  "crates/nessa-artifacts/src/infrastructure/sql/mod.rs",
  "crates/nessa-away/src/infrastructure/worktrees/removed.rs",
  "crates/nessa-away/src/infrastructure/worktrees.rs",
  "crates/nessa-aws/src/s3.rs",
  "crates/nessa-aws-setup/src/bin/fake_cloudformation.rs",
  "crates/nessa-aws-setup/src/infrastructure/aws_files.rs",
  "crates/nessa-backup/src/infrastructure/bundle.rs",
  "crates/nessa-backup/src/infrastructure/log.rs",
  "crates/nessa-catalog/src/infrastructure/prices.rs",
  "crates/nessa-changes-git/src/project_folder.rs",
  "crates/nessa-changes-git/src/reader.rs",
  "crates/nessa-chat-artifacts/src/artifact_comments.rs",
  "crates/nessa-chat-artifacts/src/show_investigation.rs",
  "crates/nessa-sync-client/src/pairing/client.rs",
  "crates/nessa-docs/src/infrastructure/sql_log.rs",
  "crates/nessa-docs/src/infrastructure/sql_log_leases.rs",
  "crates/nessa-enterprise/src/infrastructure/signer/authority.rs",
  "crates/nessa-enterprise/src/infrastructure/sql/authority_audit.rs",
  "crates/nessa-enterprise/src/infrastructure/sql/mod.rs",
  "crates/nessa-issues/src/infrastructure/store.rs",
  "crates/nessa-mcp/src/shell/infrastructure/audit.rs",
  "crates/nessa-model-egress/src/infrastructure/keys_file.rs",
  "crates/nessa-model-egress/src/infrastructure/ledger_sql.rs",
  "crates/nessa-model-egress/src/infrastructure/route_term.rs",
  "crates/nessa-model-egress/src/infrastructure/usage_reports/accounts_file.rs",
  "crates/nessa-sandbox-runner/src/composition.rs",
  "crates/nessa-sandbox-runner/src/infrastructure/processes.rs",
  "crates/nessa-sandbox-runner/src/infrastructure/snapshots.rs",
  "crates/nessa-session-store/src/record.rs",
  "crates/nessa-simulators-apple/src/serve_sim.rs",
  "crates/nessa-simulators-apple/src/xcrun.rs",
  "crates/nessa-webhooks/src/infrastructure/https.rs",
  "crates/nessa-webhooks/src/infrastructure/outbox/store.rs",
])

const WORKSPACE_CRATE_SRC = /^crates\/[^/]+\/src\//
const TEST_PATH = /\/tests\/|\/tests\.rs$/
const LOSES_THE_RUN = /(?<![.\w])spawn_blocking\b/

export function blockingRunViolations(path, text, isTest) {
  const file = normalizedPath(path)
  if (!WORKSPACE_CRATE_SRC.test(file) || (isTest ?? TEST_PATH.test(file))) return []
  if (ALLOWED_OWNERS.has(file) || LEGACY_SPAWN_BLOCKING_FILES.has(file)) return []
  const code = withoutTestItems(maskRustNonCode(text))
  if (!LOSES_THE_RUN.test(code)) return []
  return [
    "tokio's spawn_blocking loses the run: use nessa_telemetry::blocking (design/features/gateway/runs.md, DEVRUN-002)",
  ]
}
