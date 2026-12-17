const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "enterprise-authority-under-faults"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "The store commits whatever revision a change expects",
    expectedRules: ["OneWinnerPerRevision"],
    mutate: off("CheckExpected"),
  },
  {
    document,
    name: "An unavailable store writes the change and answers unavailable",
    expectedRules: ["RefusalsWroteNothing"],
    mutate: off("HoldOnRefusal"),
  },
  {
    document,
    name: "The harness counts a lost answer as nothing changed",
    expectedRules: ["AnswersMatchAudit"],
    mutate: off("CountLost"),
  },
  {
    document,
    name: "Witness: a request a writer gave up on commits later",
    expectedRules: ["Witness"],
    mutate: witness("NoLateCommit"),
  },
  {
    document,
    name: "Witness: one racing writer commits and the other conflicts",
    expectedRules: ["Witness"],
    mutate: witness("NoRaceLost"),
  },
  {
    document,
    name: "Witness: the store answers unavailable",
    expectedRules: ["Witness"],
    mutate: witness("NoUnavailableAnswer"),
  },
]
