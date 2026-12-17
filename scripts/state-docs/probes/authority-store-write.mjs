const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "enterprise-authority-store-write"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "Read without taking the write row",
    expectedRules: ["NoLostPerson"],
    mutate: off("WriteLock"),
  },
  {
    document,
    name: "Write the audit entry after the commit",
    expectedRules: ["AuditComplete"],
    mutate: off("AuditInTx"),
  },
  {
    document,
    name: "Read the fence without holding it to the commit",
    expectedRules: ["DeposedNeverCommits"],
    mutate: off("FenceHeld"),
  },
  {
    document,
    name: "Count a retired id as free",
    expectedRules: ["NoIdReuse"],
    mutate: off("IdsKept"),
  },
  {
    document,
    name: "Witness: a join carries a person bound just before it",
    expectedRules: ["Witness"],
    mutate: witness("WitnessJoinAfterBind"),
  },
  {
    document,
    name: "Witness: a founding under a retired id is refused",
    expectedRules: ["Witness"],
    mutate: witness("WitnessFoundAfterRetire"),
  },
]
