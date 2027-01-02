import { withoutTestItems } from "./policy-engine.mjs"
import { maskRustNonCode } from "./rust-boundaries.mjs"

export const STORE_OWNERS = [
  {
    fact: "whether an epoch is deposed by a fence",
    pattern:
      /\bfence\w*(?:\.get\(\))?\s*(?:>=?|<=?|!=|==)\s*(?:mine|epoch|self\.0)\b|\b(?:mine|epoch(?:\.get\(\))?)\s*(?:>=?|<=?|!=|==)\s*[a-z_.]*fence\b/,
    owners: ["crates/nessa-deployment-core/src/epoch.rs"],
  },
  {
    fact: "the epoch fence's raise and check statements",
    pattern:
      /greatest\(\s*(?:epoch|fence|\{column\})|SELECT\s+epoch\s+FROM\s+[\w."{}]*_fence\b/i,
    owners: ["crates/nessa-postgres/src/fence.rs", "crates/nessa-data/src/sql/sqlite.rs"],
  },
  {
    fact: "a Postgres pool",
    pattern: /\bnessa_postgres::Pool::new\b|\bPool::(?:new\(\s*&?[\w.]*url|single\()/,
    owners: [
      "crates/nessa-postgres/src/pool.rs",
      "crates/nessa-postgres/src/blocking.rs",
      "crates/nessa-server/src/composition/leader.rs",
      "crates/nessa-postgres/src/administration.rs",
      "crates/nessa-server/src/composition/cell.rs",
    ],
  },
  {
    fact: "a reset of an older store generation",
    pattern: /\b(?:retire_older_journal|reset_older_stores)\(/,
    owners: [
      "crates/nessa-server/src/composition/leader.rs",
      "crates/nessa-browser-session-store/src/store.rs",
      "crates/nessa-conversation-stores/src/infrastructure/store_reset.rs",
    ],
  },
  {
    fact: "a fenced SQL store opened outside the leader's acquire",
    pattern: /\bSqlStore::(?:sqlite|postgres)\(/,
    owners: [
      "crates/nessa-server/src/composition/leader.rs",
      "crates/nessa-server/src/composition/egress.rs",
    ],
  },
  {
    fact: "a new store incarnation",
    pattern:
      /\b(?:write_fresh|fresh|forget)_incarnation\(|(?<!\bfn\s+)\badopt_restore\(|(?<!\b(?:WHERE|AND|OR|ON)\s+(?:\w+\.)?)\bstore_incarnation\s*=(?!=)|\bstore_incarnation\s+uuid\b/,
    owners: [
      "crates/nessa-deployment/src/infrastructure/incarnation.rs",
      "crates/nessa-deployment/src/infrastructure/memory_lease.rs",
      "crates/nessa-postgres/src/lease.rs",
      "crates/nessa-gateway-host/src/env/namespace_lock.rs",
      "crates/nessa-gateway-host/src/host_install/infrastructure/files.rs",
      "crates/nessa-server-backup/src/restore_command.rs",
      "crates/nessa-server-backup/src/serving_restore.rs",
      "crates/nessa-server/src/composition/deployment_restore.rs",
    ],
  },
  {
    fact: "a blocking Postgres database",
    pattern: /\bBlockingDatabase::open\b/,
    owners: [
      "crates/nessa-server/src/composition/leader.rs",
      "crates/nessa-server/src/composition/egress.rs",
    ],
  },
]

const testPath = (path) => /\/tests\/|_tests?\.rs$|\/tests\.rs$/.test(path)

export function storeOwnerFailures(rustSources, rules = STORE_OWNERS) {
  const failures = []
  for (const [path, source] of rustSources) {
    if (testPath(path)) continue
    const code = withoutTestItems(source, maskRustNonCode(source))
    for (const rule of rules)
      if (rule.pattern.test(code) && !rule.owners.includes(path))
        failures.push(
          `${path}: makes ${rule.fact}, which ${rule.owners.join(" or ")} owns`,
        )
  }
  return failures
}
