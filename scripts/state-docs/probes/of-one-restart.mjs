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
    expectedRules: ["RefusesOnlyOnLoss"],
    mutate: off("DurableStore"),
  },
  {
    document,
    name: "Found a new enterprise of one over a lost store while the registry holds its people",
    expectedRules: ["PersonStable"],
    mutate: off("RefuseRemint"),
  },
  {
    document,
    name: "Make a new signing key while the organization pins the lost one",
    expectedRules: ["ViewsApply"],
    mutate: off("RefuseNewKey"),
  },
  {
    document,
    name: "Keep the sign-in source the enterprise of one was founded with",
    expectedRules: ["SourceFollowsSettings"],
    mutate: off("FollowSettings"),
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
    name: "Witness: a start refuses after a store was lost",
    expectedRules: ["Witness"],
    mutate: witness("NoRefusal"),
  },
  {
    document,
    name: "Witness: the organization pins its own key again after its pins were lost",
    expectedRules: ["Witness"],
    mutate: witness("NoRepinAfterLostPins"),
  },
]
