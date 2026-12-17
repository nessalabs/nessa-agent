const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "enterprise-join-standing"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "The holder answer carries only person ids",
    expectedRules: ["JoinKeepsStanding"],
    mutate: off("HolderCarriesStanding"),
  },
  {
    document,
    name: "Standings are compared as of the acceptance",
    expectedRules: ["JoinKeepsStanding"],
    mutate: off("CheckAtCommit"),
  },
  {
    document,
    name: "Witness: an organization joins",
    expectedRules: ["Witness"],
    mutate: witness("NoJoin"),
  },
  {
    document,
    name: "Witness: a person suspended in the enterprise of one joins",
    expectedRules: ["Witness"],
    mutate: witness("NoRefusalThenJoin"),
  },
  {
    document,
    name: "Witness: a removed person joins, removed in the destination too",
    expectedRules: ["Witness"],
    mutate: witness("NoRemovedJoins"),
  },
  {
    document,
    name: "Witness: the destination is stricter than the enterprise of one",
    expectedRules: ["Witness"],
    mutate: witness("NoStricterDest"),
  },
]
