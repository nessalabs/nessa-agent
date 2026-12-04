// Negative controls for hosted sign-in (P2-4). HostedSignIn.tla checks the
// socket's bounds on one leader (scenarios "feed" and "token");
// DirectoryFeed.tla checks the registry's two writers across leader changes.
// Each control is one edit of a model's design block, named with the rule it
// is expected to break.
const replaceOnce = (spec, from, to) => {
  if (spec.split(from).length !== 2) throw new Error(`not found once: ${from}`)
  return spec.replace(from, to)
}
const scoped = (spec, from, to, scope) =>
  replaceOnce(
    replaceOnce(spec, from, to),
    "\nControlScope == TRUE",
    `\nControlScope == ${scope}`,
  )

export const probes = [
  {
    document: "auth-hosted-sign-in",
    name: "A token brings back a membership the directory removed",
    expectedRules: ["RegistryFollowsFeed"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nJitOnlyWhenUnknown == TRUE",
        "\nJitOnlyWhenUnknown == FALSE",
        'scenario = "feed"',
      ),
  },
  {
    document: "auth-hosted-sign-in",
    name: "A sign-in writes the token's role over a role the directory changed",
    expectedRules: ["RegistryFollowsFeed"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nTokenSetsRole == FALSE",
        "\nTokenSetsRole == TRUE",
        'scenario = "feed"',
      ),
  },
  {
    document: "auth-hosted-sign-in",
    name: "The just-in-time create lands even when the feed wrote the person since it read",
    expectedRules: ["RegistryFollowsFeed"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nWriteIfUnchanged == TRUE",
        "\nWriteIfUnchanged == FALSE",
        'scenario = "feed"',
      ),
  },
  {
    document: "auth-hosted-sign-in",
    name: "The socket never re-checks the registry; only the token deadline closes it",
    expectedRules: ["EventPathBound"],
    mutate: (spec) =>
      scoped(spec, "\nRecheck == TRUE", "\nRecheck == FALSE", 'scenario = "feed"'),
  },
  {
    document: "auth-hosted-sign-in",
    name: "Refresh extends the session by a full lifetime instead of taking the new token's expiry",
    expectedRules: ["TokenPathBound"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nRefreshFromToken == TRUE",
        "\nRefreshFromToken == FALSE",
        'scenario = "token"',
      ),
  },
  {
    document: "auth-hosted-sign-in",
    name: "Witness: a refreshed session outlives its first token",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nWitness == TRUE",
        '\nWitness == ~(sess = "open" /\\ deadline > TTL)',
        'scenario = "token"',
      ),
  },
  {
    document: "auth-directory-feed",
    name: "Save the feed cursor before the fact it names; a leader change in between loses the fact",
    expectedRules: ["RegistryFollowsFeed"],
    mutate: (spec) =>
      scoped(spec, "\nAtomicCursor == TRUE", "\nAtomicCursor == FALSE", 'token = "none"'),
  },
  {
    document: "auth-directory-feed",
    name: "The registry takes a write with neither its fence nor a check of what it read",
    expectedRules: ["CursorNeverRegresses"],
    mutate: (spec) =>
      scoped(
        replaceOnce(spec, "\nFenceCheck == TRUE", "\nFenceCheck == FALSE"),
        "\nWriteIfUnchanged == TRUE",
        "\nWriteIfUnchanged == FALSE",
        'token = "none"',
      ),
  },
  {
    document: "auth-directory-feed",
    name: "Guard check: with no fence a paused old leader's write lands (contract 3 requires the fence)",
    expectedRules: ["NoDeposedWrite"],
    mutate: (spec) => replaceOnce(spec, "\nFenceCheck == TRUE", "\nFenceCheck == FALSE"),
  },
  {
    document: "auth-directory-feed",
    name: "A new leader admits sign-ins before it caught the feed up and lets in a removed person",
    expectedRules: ["NoAdmitAfterKnownRemoval"],
    mutate: (spec) =>
      replaceOnce(spec, "\nCatchUpBeforeServe == TRUE", "\nCatchUpBeforeServe == FALSE"),
  },
  {
    document: "auth-directory-feed",
    name: "Witness: the new leader admits the same token",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "\nWitness == TRUE",
        '\nWitness == ~(failed /\\ ready /\\ lead = "b" /\\ reg \\in Roles /\\ token # "none")',
      ),
  },
]
