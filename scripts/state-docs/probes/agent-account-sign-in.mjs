const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const flag = (spec, name) => replaceOnce(spec, `\n${name} == TRUE`, `\n${name} == FALSE`)

const noRefreshAfter = (spec) =>
  replaceOnce(spec, "\nControlScope == TRUE", '\nControlScope == statusMark["personal"] = 0')

const narrowed = (spec, name) => noRefreshAfter(flag(spec, name))

const witness = (spec, claim) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

const stillRefused =
  'StillRefused(a) == evidence[a].kind = "refused" /\\ evidence[a].ver = Version(a)'

export const probes = [
  {
    document: "gateway-agent-account-sign-in",
    name: "Keep sign-in evidence per agent, not per account",
    expectedRules: ["OtherAccountUnaffected"],
    mutate: (spec) => narrowed(spec, "KeyByAccount"),
  },
  {
    document: "gateway-agent-account-sign-in",
    name: "Let signing in to one account move every account's version",
    expectedRules: ["OtherAccountUnaffected"],
    mutate: (spec) => narrowed(spec, "VersionByAccount"),
  },
  {
    document: "gateway-agent-account-sign-in",
    name: "Take the version from a digest of the agent's status answer",
    expectedRules: ["RefusedUnchangedMeansNeeds", "SignInClears"],
    mutate: (spec) => narrowed(spec, "VersionFromStamp"),
  },
  {
    document: "gateway-agent-account-sign-in",
    name: "Ask readiness with one account's environment for every account",
    expectedRules: ["ProbeReadsOwnAccount"],
    mutate: (spec) => flag(spec, "ProbeByAccount"),
  },
  {
    document: "gateway-agent-account-sign-in",
    name: "Read Nessa's stored credential by agent for every account",
    expectedRules: ["FolderUsesOwnLogin"],
    mutate: (spec) => narrowed(spec, "StoredByAccount"),
  },
  {
    document: "gateway-agent-account-sign-in",
    name: "Keep a removed account's evidence",
    expectedRules: ["RemovedAccountIgnored"],
    mutate: (spec) => narrowed(spec, "DropOnRemove"),
  },
  {
    document: "gateway-agent-account-sign-in",
    name: "Take a turn result that arrives after its account was removed",
    expectedRules: ["RemovedAccountIgnored"],
    mutate: (spec) => narrowed(spec, "IgnoreRemoved"),
  },
  {
    document: "gateway-agent-account-sign-in",
    name: "Let whichever same-moment report arrives first stand",
    expectedRules: ["SameMomentWorkedWins"],
    mutate: (spec) => flag(spec, "WorkedWinsTie"),
  },
  {
    document: "gateway-agent-account-sign-in",
    name: "Let an older turn's report replace a newer one",
    expectedRules: ["KeepsNewest"],
    mutate: (spec) => narrowed(spec, "NewerOnly"),
  },
  {
    document: "gateway-agent-account-sign-in",
    name: "Keep saying sign in after the account signed in again",
    expectedRules: ["SignInClears"],
    mutate: (spec) =>
      replaceOnce(spec, stillRefused, 'StillRefused(a) == evidence[a].kind = "refused"'),
  },
  {
    document: "gateway-agent-account-sign-in",
    name: "Ignore sign-in refusals",
    expectedRules: ["RefusedUnchangedMeansNeeds"],
    mutate: (spec) => replaceOnce(spec, stillRefused, "StillRefused(a) == FALSE"),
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
    name: "Witness: a token refresh leaves a standing refusal in place",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        '~(evidence["personal"].kind = "refused" /\\ statusMark["personal"] > 0 /\\ Readiness("personal") = "needs")',
      ),
  },
  {
    document: "gateway-agent-account-sign-in",
    name: "Witness: signing the same account in again clears its card",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        '~(evidence["personal"].kind = "refused" /\\ stamp["personal"] > evidence["personal"].seen /\\ Readiness("personal") = "ready")',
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
