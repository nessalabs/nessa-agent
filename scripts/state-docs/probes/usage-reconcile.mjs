const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "gateway-usage-reconcile"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (claim) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

export const probes = [
  {
    document,
    name: "Decide the charge from a read made before the write transaction",
    expectedRules: ["ChargedOncePerDay"],
    mutate: off("InsertGuardsCharge"),
  },
  {
    document,
    name: "Charge the period read before the write transaction",
    expectedRules: ["ChargedOncePerDay"],
    mutate: off("ChargeInWritePeriod"),
  },
  {
    document,
    name: "Write a day while a request admitted in it is still in flight",
    expectedRules: ["NoCostCountedTwice"],
    mutate: off("WaitForOpenPermits"),
  },
  {
    document,
    name: "Read the ledger's cost for the day before the write transaction",
    expectedRules: ["NoCostCountedTwice"],
    mutate: off("LedgerReadInWrite"),
  },
  {
    document,
    name: "Compare a day's cost with that day's ledger rows alone",
    expectedRules: ["NoCostCountedTwice"],
    mutate: off("CarryTheSurplus"),
  },
  {
    document,
    name: "Carry a day's ledger sum over its provider sum, whatever it took from the day before",
    expectedRules: ["NoCostCountedTwice"],
    mutate: off("CarryNetOfUse"),
  },
  {
    document,
    name: "Witness: a second runner reaches a day that is already written",
    expectedRules: ["Witness"],
    mutate: witness("NoSecondRunnerOnAWrittenDay"),
  },
  {
    document,
    name: "Witness: a day is written with unattributed cost",
    expectedRules: ["Witness"],
    mutate: witness("NoUnattributedCost"),
  },
  {
    document,
    name: "Witness: a day is written after the period rolled",
    expectedRules: ["Witness"],
    mutate: witness("NoWriteAfterRoll"),
  },
  {
    document,
    name: "Witness: a day carries a surplus to the next",
    expectedRules: ["Witness"],
    mutate: witness("NoSurplusCarried"),
  },
  {
    document,
    name: "Witness: two days in a row carry a surplus",
    expectedRules: ["Witness"],
    mutate: witness("NoSurplusCarriedTwice"),
  },
]
