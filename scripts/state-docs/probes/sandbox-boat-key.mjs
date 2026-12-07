const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (claim) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

const scope = (claim) => (spec) =>
  replaceOnce(spec, "\nControlScope == TRUE", `\nControlScope == ${claim}`)
const safetyOnly = (spec) =>
  replaceOnce(
    spec,
    '\nSweptAway == \\A m \\in Ids : (sandboxes[m] = "retiring") ~> (sandboxes[m] = "gone")',
    "\nSweptAway == []TypeOK",
  )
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
    name: "A deployment listing that hides a labelled sandbox Boat still holds",
    expectedRules: ["RetiredIsSwept"],
    mutate: both(off("SweepSeesRetired"), safetyOnly),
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
  {
    document,
    name: "Witness: Boat refuses a delete after the label went on",
    expectedRules: ["Witness"],
    mutate: witness("NoRefusedDelete"),
  },
]
