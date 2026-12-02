const access = "auth-group-access"
const registry = "auth-group-registry"

export const probes = [
  {
    document: access,
    name: "Reuse the turn's first decision for later tool calls",
    expectedRules: ["NoAccessAfterRemoval"],
    mutate: (spec) =>
      spec.replace(`LET ok == In(Closure, owner) IN`, `LET ok == turnOk IN`),
  },
  {
    document: access,
    name: "Send a page without reading the closure",
    expectedRules: ["NoAccessAfterRemoval"],
    mutate: (spec) =>
      spec.replace(`  /\\ streamOn\n  /\\ "g2" \\in Closure\n`, `  /\\ streamOn\n`),
  },
  {
    document: access,
    name: "Transfer to an owner the actor is not in",
    expectedRules: ["TransferByMember"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ In(Closure, owner)\n  /\\ In(Closure, o)\n`,
        `  /\\ In(Closure, owner)\n`,
      ),
  },
  {
    document: registry,
    name: "Delete the group that owns the channel",
    expectedRules: ["OwnedByLiveOwner"],
    mutate: (spec) => spec.replace(`  /\\ g # Owned\n`, ``),
  },
  {
    document: registry,
    name: "Skip the cycle check on a move",
    expectedRules: ["Acyclic"],
    mutate: (spec) => spec.replace(`       /\\ \\A h \\in live : Rooted(par, h)\n`, ``),
  },
  {
    document: registry,
    name: "Skip the depth cap on a move",
    expectedRules: ["DepthCapped"],
    mutate: (spec) => spec.replace(`       /\\ \\A h \\in live : Shallow(par, h)\n`, ``),
  },
  {
    document: registry,
    name: "Let an admin add themselves to a group",
    expectedRules: ["NoSelfMembership"],
    mutate: (spec) => spec.replace(`  /\\ x # Admin\n`, ``),
  },
  {
    document: registry,
    name: "Apply both edits made from the same revision",
    expectedRules: ["NoLostEdit"],
    mutate: (spec) =>
      spec.replace(`IF pending[e] = rev /\\ rev < MaxRev`, `IF rev < MaxRev`),
  },
]
