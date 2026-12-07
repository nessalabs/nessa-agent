const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (claim) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

const scope = (claim) => (spec) =>
  replaceOnce(spec, "\nControlScope == TRUE", `\nControlScope == ${claim}`)
const both =
  (...changes) =>
  (spec) =>
    changes.reduce((changed, change) => change(changed), spec)

const document = "gateway-sandbox-boat-key"

export const probes = [
  {
    document,
    name: "An adapter that sends a fresh Idempotency-Key with each create",
    expectedRules: ["AtMostOneLive", "AnswersAgree"],
    mutate: both(off("IdempotencyIsKey"), scope('destroyed = "no"')),
  },
  {
    document,
    name: "A create that answers the sandbox Boat names without reading it",
    expectedRules: ["NoDeadAnswer", "RetiredAnswered"],
    mutate: off("ReturnedStateRead"),
  },
  {
    document,
    name: "A destroy that deletes without the retired label first",
    expectedRules: ["NoDeadAnswer", "RetiredAnswered"],
    mutate: off("LabelBeforeDelete"),
  },
  {
    document,
    name: "Witness: a create answers a sandbox",
    expectedRules: ["Witness"],
    mutate: witness("NoAnswer"),
  },
  {
    document,
    name: "Witness: a create after the destroy answers retired",
    expectedRules: ["Witness"],
    mutate: witness("NoRetired"),
  },
  {
    document,
    name: "Witness: a create with another body is refused and still answers the sandbox",
    expectedRules: ["Witness"],
    mutate: witness("NoAnswerAfterRefusal"),
  },
  {
    document,
    name: "Witness: Boat forgets the key of a sandbox",
    expectedRules: ["Witness"],
    mutate: witness("NoForgottenKey"),
  },
]
