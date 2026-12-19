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
    name: "Open a record that lacks people the registry holds",
    expectedRules: ["PersonStable"],
    mutate: off("CheckMembers"),
  },
  {
    document,
    name: "Open a record of another enterprise than the pinned one",
    expectedRules: ["FollowsPinnedEnterprise"],
    mutate: off("CheckEnterprise"),
  },
  {
    document,
    name: "Open a record older than the view the organization applied",
    expectedRules: ["ViewNeverGoesBack"],
    mutate: off("CheckRevision"),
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
    name: "Witness: the organization pins its own key again after its link store was lost",
    expectedRules: ["Witness"],
    mutate: witness("NoRepinAfterLostLink"),
  },
  {
    document,
    name: "Witness: the gateway runs on a record restored from a copy",
    expectedRules: ["Witness"],
    mutate: witness("NoRunAfterRestore"),
  },
  {
    document,
    name: "Witness: the gateway runs again at its last start after two losses",
    expectedRules: ["Witness"],
    mutate: witness("NoRunAfterTwoLosses"),
  },
]
