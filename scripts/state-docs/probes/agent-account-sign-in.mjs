const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const flag = (spec, name) => replaceOnce(spec, `\n${name} == TRUE`, `\n${name} == FALSE`)

const oneEvent = (spec) =>
  replaceOnce(spec, "\nControlScope == TRUE", "\nControlScope == events < MaxEvents")

const narrowed = (spec, name) => oneEvent(flag(spec, name))

const witness = (spec, claim) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

const stillRefused =
  'StillRefused(a) == evidence[a].kind = "refused" /\\ evidence[a].ver = Version(a)'

const document = "gateway-agent-account-sign-in"

export const probes = [
  {
    document,
    name: "Keep sign-in evidence per agent, not per account",
    expectedRules: ["OtherAccountUnaffected"],
    mutate: (spec) => narrowed(spec, "KeyByAccount"),
  },
  {
    document,
    name: "Let signing in to one account move every account's version",
    expectedRules: ["OtherAccountUnaffected"],
    mutate: (spec) => flag(spec, "VersionByAccount"),
  },
  {
    document,
    name: "Take the version from a digest of the agent's status answer",
    expectedRules: ["SignInClears"],
    mutate: (spec) => flag(spec, "VersionFromStamp"),
  },
  {
    document,
    name: "Take an API key account's version from the agent's stored item",
    expectedRules: ["SignInClears", "OtherAccountUnaffected"],
    mutate: (spec) => flag(spec, "KeyVersionOwnItem"),
  },
  {
    document,
    name: "Ask readiness with one account's environment for every account",
    expectedRules: ["ProbeReadsOwnAccount"],
    mutate: (spec) => flag(spec, "ProbeByAccount"),
  },
  {
    document,
    name: "Read Nessa's stored credential by agent for every account",
    expectedRules: ["FolderUsesOwnLogin", "KeyUsesOwnItem"],
    mutate: (spec) => narrowed(spec, "StoredByAccount"),
  },
  {
    document,
    name: "Keep a removed account's evidence",
    expectedRules: ["RemovedAccountIgnored"],
    mutate: (spec) => flag(spec, "DropOnRemove"),
  },
  {
    document,
    name: "Take a turn result that arrives after its account was removed",
    expectedRules: ["RemovedAccountIgnored"],
    mutate: (spec) => flag(spec, "IgnoreRemoved"),
  },
  {
    document,
    name: "Let whichever same-moment report arrives first stand",
    expectedRules: ["SameMomentWorkedWins"],
    mutate: (spec) => flag(spec, "WorkedWinsTie"),
  },
  {
    document,
    name: "Let an older turn's report replace a newer one",
    expectedRules: ["KeepsNewest"],
    mutate: (spec) => flag(spec, "NewerOnly"),
  },
  {
    document,
    name: "Keep saying sign in after the account signed in again",
    expectedRules: ["SignInClears"],
    mutate: (spec) =>
      replaceOnce(spec, stillRefused, 'StillRefused(a) == evidence[a].kind = "refused"'),
  },
  {
    document,
    name: "Ignore sign-in refusals",
    expectedRules: ["RefusedUnchangedMeansNeeds"],
    mutate: (spec) => replaceOnce(spec, stillRefused, "StillRefused(a) == FALSE"),
  },
  {
    document,
    name: "Witness: one account needs signing in while the other is ready",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        '~(evidence["personal"].kind = "refused" /\\ Readiness("personal") = "needs" /\\ Readiness("work") = "ready")',
      ),
  },
  {
    document,
    name: "Witness: a refresh that moved the stamp leaves a later refusal standing",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        '~(cause["personal"] = "refresh" /\\ evidence["personal"].kind = "refused" /\\ Readiness("personal") = "needs")',
      ),
  },
  {
    document,
    name: "Witness: an MCP sign-in clears the card early while the login is still revoked",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        '~(cause["personal"] = "other" /\\ login["personal"] = "revoked" /\\ evidence["personal"].kind = "refused" /\\ Readiness("personal") = "ready")',
      ),
  },
  {
    document,
    name: "Witness: the card comes back on the next refused turn after an MCP sign-in",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        '~(cause["personal"] = "other" /\\ evidence["personal"].kind = "refused" /\\ evidence["personal"].runStamp = stamp["personal"] /\\ Readiness("personal") = "needs")',
      ),
  },
  {
    document,
    name: "Witness: signing the same account in again clears its card",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        '~(cause["personal"] = "signIn" /\\ evidence["personal"].kind = "refused" /\\ stamp["personal"] > evidence["personal"].seen /\\ Readiness("personal") = "ready")',
      ),
  },
  {
    document,
    name: "Witness: replacing a refused API key clears its card",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        '~(cause["key"] = "signIn" /\\ evidence["key"].kind = "refused" /\\ stamp["key"] > evidence["key"].seen /\\ Readiness("key") = "ready")',
      ),
  },
  {
    document,
    name: "Witness: a turn result arrives after its account was removed",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(spec, '~(~present["work"] /\\ \\E o \\in pending : o.acct = "work")'),
  },
]
