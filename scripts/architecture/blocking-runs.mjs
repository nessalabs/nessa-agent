import { maskRustNonCode } from "./rust-boundaries.mjs"

const CRATES = [
  "nessa-account-key",
  "nessa-conversation",
  "nessa-copies",
  "nessa-gateway",
  "nessa-gateway-desk",
  "nessa-gateway-machines",
  "nessa-gateway-people",
  "nessa-gateway-sessions",
  "nessa-gateway-work",
  "nessa-publish",
  "nessa-server",
  "nessa-shared-docs",
]

export const NOT_YET = [
  "crates/nessa-account-key/src/infrastructure/sqlite.rs",
  "crates/nessa-account-key/src/infrastructure/vault_codes.rs",
  "crates/nessa-copies/src/infrastructure/sql.rs",
  "crates/nessa-gateway/src/nessa_cloud/copies/infrastructure/source.rs",
  "crates/nessa-gateway/src/nessa_cloud/infrastructure/vault_store.rs",
  "crates/nessa-shared-docs/src/infrastructure/app_moving.rs",
]

const LOSES_THE_RUN = /(?<![.\w])spawn_blocking\b/

export function blockingRunViolations(path, text) {
  if (!CRATES.some((crate) => path.startsWith(`crates/${crate}/src/`))) return []
  const loses = LOSES_THE_RUN.test(maskRustNonCode(text))
  if (NOT_YET.includes(path))
    return loses ? [] : ["keeps its run now: take it off NOT_YET in blocking-runs.mjs"]
  return loses
    ? [
        "tokio's spawn_blocking loses the run: use nessa_telemetry::blocking (design/features/gateway/runs.md, DEVRUN-002)",
      ]
    : []
}
