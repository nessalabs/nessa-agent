const ledger = "gateway-token-usage-ledger"

export const probes = [
  {
    document: ledger,
    name: "Insert a row on every write, with no key",
    expectedRules: ["OneRowPerTurn"],
    mutate: (spec) =>
      spec.replace(
        `  IF saved[t] = "usage" /\\ rows[t] = 0\n`,
        `  IF saved[t] = "usage" /\\ rows[t] < 2\n`,
      ),
  },
  {
    document: ledger,
    name: "Write a row for a settlement that named no counts",
    expectedRules: ["NoEstimate"],
    mutate: (spec) =>
      spec.replace(
        `  IF saved[t] = "usage" /\\ rows[t] = 0\n`,
        `  IF saved[t] # "none" /\\ rows[t] = 0\n`,
      ),
  },
  {
    document: ledger,
    name: "Clear the unfinished mark before the catch-up",
    expectedRules: ["NoLostUsage"],
    mutate: (spec) => spec.replace(`  /\\ Idle\n  /\\ Ledgered\n`, `  /\\ Idle\n`),
  },
  {
    document: ledger,
    name: "Transfer a conversation before its counts are written",
    expectedRules: ["OwnerAsItWas"],
    mutate: (spec) =>
      spec.replace(`  /\\ o # owner\n  /\\ Ledgered\n`, `  /\\ o # owner\n`),
  },
]
