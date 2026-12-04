export const STORE_OWNERS = [
  {
    fact: "the epoch fence's raise and check statements",
    pattern: /greatest\(\s*epoch|_fence\s+FOR\s+SHARE/i,
    owners: ["crates/nessa-postgres/src/fence.rs", "crates/nessa-sql/src/sqlite.rs"],
  },
  {
    fact: "a Postgres pool",
    pattern: /\bnessa_postgres::Pool::new\b|\bPool::new\(\s*&?[\w.]*url/,
    owners: [
      "crates/nessa-postgres/src/pool.rs",
      "crates/nessa-postgres/src/blocking.rs",
      "crates/nessa-server/src/composition/leader.rs",
    ],
  },
  {
    fact: "a blocking Postgres database",
    pattern: /\bBlockingDatabase::open\b/,
    owners: ["crates/nessa-server/src/composition/leader.rs"],
  },
]

const testPath = (path) => /\/tests\/|_tests?\.rs$|\/tests\.rs$/.test(path)

export function storeOwnerFailures(rustSources, rules = STORE_OWNERS) {
  const failures = []
  for (const [path, source] of rustSources) {
    if (testPath(path)) continue
    const code = source.replace(/#\[cfg\(test\)\][\s\S]*$/, "")
    for (const rule of rules)
      if (rule.pattern.test(code) && !rule.owners.includes(path))
        failures.push(
          `${path}: makes ${rule.fact}, which ${rule.owners.join(" or ")} owns`,
        )
  }
  return failures
}
