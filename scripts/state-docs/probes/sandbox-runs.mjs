const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const both = (first, second) => (spec) => second(first(spec))
const scope = (text) => (spec) =>
  replaceOnce(spec, "\nControlScope == TRUE", `\nControlScope == ${text}`)
const only = (name) => scope(`scenario = "${name}"`)
const witness = (claim) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

const document = "gateway-sandbox-runs"

export const probes = [
  {
    document,
    name: "A table that takes frames from any connection",
    expectedRules: ["DeliveredIsPrefix"],
    mutate: off("CheckLink"),
  },
  {
    document,
    name: "A table that takes frames of any command epoch",
    expectedRules: ["DeliveredIsPrefix"],
    mutate: off("CheckEpoch"),
  },
  {
    document,
    name: "A table that delivers a replayed output frame again",
    expectedRules: ["DeliveredIsPrefix"],
    mutate: both(off("DropRepeats"), only("output")),
  },
  {
    document,
    name: "A table that sends before the link is adopted",
    expectedRules: ["SendsOnlyOnAdoptedLink", "LostOnlyWhenUnheld"],
    mutate: both(off("SendOnAdopted"), only("input")),
  },
  {
    document,
    name: "A table that keeps a run the adopting runner did not list",
    expectedRules: ["NoGhostRun"],
    mutate: off("LostByListing"),
  },
  {
    document,
    name: "A table that loses a run as soon as its link closes",
    expectedRules: ["LostOnlyWhenUnheld"],
    mutate: off("BudgetBeforeLost"),
  },
  {
    document,
    name: "A table that takes input past the unacked bound",
    expectedRules: ["UnackedInputBounded"],
    mutate: off("BoundInput"),
  },
  {
    document,
    name: "A table that takes an end after the run ended",
    expectedRules: ["EndAbsorbs"],
    mutate: both(off("AbsorbEnd"), scope(`scenario = "input" /\\ ends <= 2`)),
  },
  {
    document,
    name: "Witness: every output frame is delivered",
    expectedRules: ["Witness"],
    mutate: witness("NoFullDelivery"),
  },
  {
    document,
    name: "Witness: a run ends with its process's exit",
    expectedRules: ["Witness"],
    mutate: witness("NoExit"),
  },
  {
    document,
    name: "Witness: a run the restarted runner forgot ends lost",
    expectedRules: ["Witness"],
    mutate: witness("NoNotHeld"),
  },
  {
    document,
    name: "Witness: a run ends lost past the budget",
    expectedRules: ["Witness"],
    mutate: witness("NoUnreachable"),
  },
  {
    document,
    name: "Witness: another generation supersedes the run",
    expectedRules: ["Witness"],
    mutate: witness("NoSupersede"),
  },
  {
    document,
    name: "Witness: the process takes input",
    expectedRules: ["Witness"],
    mutate: witness("NoInput"),
  },
]
