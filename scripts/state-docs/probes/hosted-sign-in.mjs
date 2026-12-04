// Negative controls for hosted sign-in (P2-4). The model checks three
// scenarios (feed, token, failover); each control is scoped to the one it
// needs. Each control is one edit of the design block, named
// with the rule it is expected to break.
const replaceOnce = (spec, from, to) => {
  if (spec.split(from).length !== 2) throw new Error(`not found once: ${from}`)
  return spec.replace(from, to)
}
const scoped = (spec, from, to, scope) =>
  replaceOnce(replaceOnce(spec, from, to), "\nControlScope == TRUE", `\nControlScope == ${scope}`)

export const probes = [
  {
    document: "auth-hosted-sign-in",
    name: "A token brings back a membership the directory removed",
    expectedRules: ["RegistryFollowsFeed"],
    mutate: (spec) =>
      scoped(spec, "\nJitOnlyWhenUnknown == TRUE", "\nJitOnlyWhenUnknown == FALSE", 'scenario = "feed"'),
  },
  {
    document: "auth-hosted-sign-in",
    name: "The socket never re-checks the registry; only the token deadline closes it",
    expectedRules: ["EventPathBound"],
    mutate: (spec) => scoped(spec, "\nRecheck == TRUE", "\nRecheck == FALSE", 'scenario = "feed"'),
  },
  {
    document: "auth-hosted-sign-in",
    name: "Refresh extends the session by a full lifetime instead of taking the new token's expiry",
    expectedRules: ["DeadlineFromToken"],
    mutate: (spec) =>
      scoped(spec, "\nRefreshFromToken == TRUE", "\nRefreshFromToken == FALSE", 'scenario = "token"'),
  },
  {
    document: "auth-hosted-sign-in",
    name: "Witness: a refreshed session outlives its first token",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      scoped(spec, "\nWitness == TRUE", '\nWitness == ~(sess = "open" /\\ deadline > TTL)', 'scenario = "token"'),
  },
  {
    document: "auth-hosted-sign-in",
    name: "Save the feed cursor before the fact it names; a leader change in between loses the fact",
    expectedRules: ["RegistryFollowsFeed"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nAtomicCursor == TRUE",
        "\nAtomicCursor == FALSE",
        'scenario = "failover" /\\ tokens = {}',
      ),
  },
  {
    document: "auth-hosted-sign-in",
    name: "The registry takes a projection write with neither its fence nor the cursor it was read at",
    expectedRules: ["CursorNeverRegresses"],
    mutate: (spec) =>
      scoped(
        replaceOnce(spec, "\nFenceCheck == TRUE", "\nFenceCheck == FALSE"),
        "\nCursorCas == TRUE",
        "\nCursorCas == FALSE",
        'scenario = "failover"',
      ),
  },
  {
    document: "auth-hosted-sign-in",
    name: "Witness: the same token signs in again on the new leader",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      scoped(spec, "\nWitness == TRUE", '\nWitness == ~(failed /\\ sess = "open")', 'scenario = "failover"'),
  },
]
