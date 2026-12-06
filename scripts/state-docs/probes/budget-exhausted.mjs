const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const witness = (spec, claim) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

export const probes = [
  {
    document: "gateway-budget-exhausted",
    name: "Mark a turn only when told of its refusal",
    expectedRules: ["BudgetRefusedEndsExhausted"],
    mutate: (spec) => replaceOnce(spec, "\nCheckAtSettle == TRUE", "\nCheckAtSettle == FALSE"),
  },
  {
    document: "gateway-budget-exhausted",
    name: "Mark whichever turn is running when the refusal is read",
    expectedRules: ["NoExhaustedWithoutRefusal"],
    mutate: (spec) => replaceOnce(spec, "\nKeyByTurn == TRUE", "\nKeyByTurn == FALSE"),
  },
  {
    document: "gateway-budget-exhausted",
    name: "Witness: a turn ends showing budgetExhausted",
    expectedRules: ["Witness"],
    mutate: (spec) => witness(spec, "~(\\E t \\in Turns : Shown(t))"),
  },
  {
    document: "gateway-budget-exhausted",
    name: "Witness: a refused turn completes after the limit is raised",
    expectedRules: ["Witness"],
    mutate: (spec) => witness(spec, '~(\\E t \\in Turns : t \\in refused /\\ ended[t] = "ok")'),
  },
]
