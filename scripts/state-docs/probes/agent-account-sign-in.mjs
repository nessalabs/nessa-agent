const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const flag = (spec, name) => replaceOnce(spec, `\n${name} == TRUE`, `\n${name} == FALSE`)

const witness = (spec, claim) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

export const probes = [
  {
    document: "gateway-agent-account-sign-in",
    name: "Keep sign-in evidence per agent, not per account",
    expectedRules: ["OtherAccountUnaffected"],
    mutate: (spec) => flag(spec, "KeyByAccount"),
  },
  {
    document: "gateway-agent-account-sign-in",
    name: "Let signing in to one account move every account's version",
    expectedRules: ["OtherAccountUnaffected"],
    mutate: (spec) => flag(spec, "VersionByAccount"),
  },
  {
    document: "gateway-agent-account-sign-in",
    name: "Ask readiness with one account's environment for every account",
    expectedRules: ["ProbeReadsOwnAccount"],
    mutate: (spec) => flag(spec, "ProbeByAccount"),
  },
  {
    document: "gateway-agent-account-sign-in",
    name: "Keep a removed account's evidence",
    expectedRules: ["RemovedAccountIgnored"],
    mutate: (spec) => flag(spec, "DropOnRemove"),
  },
  {
    document: "gateway-agent-account-sign-in",
    name: "Take a turn result that arrives after its account was removed",
    expectedRules: ["RemovedAccountIgnored"],
    mutate: (spec) => flag(spec, "IgnoreRemoved"),
  },
  {
    document: "gateway-agent-account-sign-in",
    name: "Let whichever same-moment report arrives first stand",
    expectedRules: ["SameMomentWorkedWins"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        '    \\/ o.at = e.at /\\ o.kind = "worked" /\\ e.kind = "refused"',
        "    \\/ FALSE",
      ),
  },
  {
    document: "gateway-agent-account-sign-in",
    name: "Let an older turn's report replace a newer one",
    expectedRules: ["KeepsNewest"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "Take(o) == Outranks(o, evidence[o.acct]) /\\ (present[o.acct] \\/ ~IgnoreRemoved)",
        "Take(o) == present[o.acct] \\/ ~IgnoreRemoved",
      ),
  },
  {
    document: "gateway-agent-account-sign-in",
    name: "Keep saying sign in after the account signed in again",
    expectedRules: ["SignInClears"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        'StillRefused(a) == evidence[a].kind = "refused" /\\ evidence[a].ver = version[a]',
        'StillRefused(a) == evidence[a].kind = "refused"',
      ),
  },
  {
    document: "gateway-agent-account-sign-in",
    name: "Ignore sign-in refusals",
    expectedRules: ["RefusedUnchangedMeansNeeds"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        'StillRefused(a) == evidence[a].kind = "refused" /\\ evidence[a].ver = version[a]',
        "StillRefused(a) == FALSE",
      ),
  },
  {
    document: "gateway-agent-account-sign-in",
    name: "Witness: one account needs signing in while the other is ready",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        '~(evidence["personal"].kind = "refused" /\\ Readiness("personal") = "needs" /\\ Readiness("work") = "ready")',
      ),
  },
  {
    document: "gateway-agent-account-sign-in",
    name: "Witness: a turn result arrives after its account was removed",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(spec, '~(~present["work"] /\\ \\E o \\in pending : o.acct = "work")'),
  },
]
