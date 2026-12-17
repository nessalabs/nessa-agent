const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "enterprise-leave-carry"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "The authority forgets which organization bound a person",
    expectedRules: ["KeepsEveryoneBound"],
    mutate: off("TrackBinds"),
  },
  {
    document,
    name: "The organization asks to leave with members it never published",
    expectedRules: ["OwnLeaveKeepsMembers"],
    mutate: off("PublishBeforeLeave"),
  },
  {
    document,
    name: "A leave does not fold the kept publication into what is carried",
    expectedRules: ["KeepsLastPublication"],
    mutate: off("FoldOnLeave"),
  },
  {
    document,
    name: "Every publication adds its members to what is carried",
    expectedRules: ["KeepsNobodyElse"],
    mutate: off("CarryOnlyAtLeave"),
  },
  {
    document,
    name: "Witness: a leave finishes",
    expectedRules: ["Witness"],
    mutate: witness("NoFinish"),
  },
  {
    document,
    name: "Witness: a bind is in flight while Leaving",
    expectedRules: ["Witness"],
    mutate: witness("NoBindWhileLeaving"),
  },
  {
    document,
    name: "Witness: a person added from the directory is carried",
    expectedRules: ["Witness"],
    mutate: witness("NoKnownAdded"),
  },
  {
    document,
    name: "Witness: a removed organization leaves a directory-added member behind",
    expectedRules: ["Witness"],
    mutate: witness("NoRemovalLoss"),
  },
  {
    document,
    name: "Witness: a person who is no longer a member is carried",
    expectedRules: ["Witness"],
    mutate: witness("NoExtraCarried"),
  },
]
