const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "enterprise-of-one-restart"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "Keep the enterprise of one in memory and found it again at each start",
    expectedRules: ["PersonStable"],
    mutate: off("DurableStore"),
  },
  {
    document,
    name: "Make a new signing key at each start",
    expectedRules: ["ViewsApply"],
    mutate: off("EnsureSigner"),
  },
  {
    document,
    name: "Keep the sign-in source the enterprise of one was founded with",
    expectedRules: ["SourceFollowsSettings"],
    mutate: off("FollowSettings"),
  },
  {
    document,
    name: "Found the enterprise of one again over the stored one",
    expectedRules: ["StartsAgain"],
    mutate: off("FoundOnlyEmpty"),
  },
  {
    document,
    name: "Witness: the gateway restarts",
    expectedRules: ["Witness"],
    mutate: witness("NoRestart"),
  },
  {
    document,
    name: "Witness: the pair is bound under both issuers",
    expectedRules: ["Witness"],
    mutate: witness("NoSecondIssuer"),
  },
  {
    document,
    name: "Witness: settings return to an issuer and the pair keeps its person",
    expectedRules: ["Witness"],
    mutate: witness("NoReturnToIssuer"),
  },
]
