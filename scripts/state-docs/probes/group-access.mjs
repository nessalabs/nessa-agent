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
    name: "Delete the group while a give-to-group hold is kept",
    expectedRules: ["OwnedByLiveOwner"],
    mutate: (spec) => spec.replace(`DeleteG2 ==\n  /\\ Registry\n`, `DeleteG2 ==\n`),
  },
  {
    document: access,
    name: "Send a group-owned turn's question to its owner",
    expectedRules: ["AskToInitiator"],
    mutate: (spec) => spec.replace(`AskTarget == "p"`, `AskTarget == owner.id`),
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
    name: "Skip the cycle check before saving",
    expectedRules: ["Acyclic"],
    mutate: (spec) => spec.replace(`    /\\ \\A g \\in live : Rooted(par, g)\n`, ``),
  },
  {
    document: registry,
    name: "Skip the depth cap before saving",
    expectedRules: ["DepthCapped"],
    mutate: (spec) => spec.replace(`    /\\ \\A g \\in live : Shallow(par, g)\n`, ``),
  },
  {
    document: registry,
    name: "Let an admin add themselves to a group",
    expectedRules: ["NoSelfMembership"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ x # Admin\n  /\\ Commit(e, parent, status, [members EXCEPT ![g] = @ \\cup {x}])`,
        `  /\\ Commit(e, parent, status, [members EXCEPT ![g] = @ \\cup {x}])`,
      ),
  },
  {
    document: registry,
    name: "Apply an edit made from an older revision",
    expectedRules: ["NoLostEdit"],
    mutate: (spec) => spec.replace(`  /\\ IF base[e] = rev\n`, `  /\\ IF TRUE\n`),
  },
  {
    document: registry,
    name: "Keep a deleted group's members",
    expectedRules: ["MembersOnlyInLiveGroups"],
    mutate: (spec) =>
      spec.replace(
        `[status EXCEPT ![g] = "deleted"], [members EXCEPT ![g] = {}])`,
        `[status EXCEPT ![g] = "deleted"], members)`,
      ),
  },
  {
    document: registry,
    name: "Give a disabled membership its groups",
    expectedRules: ["DisabledHasNoClosure"],
    mutate: (spec) => spec.replace(`  IF x \\notin active THEN {}\n  ELSE `, `  `),
  },
]
