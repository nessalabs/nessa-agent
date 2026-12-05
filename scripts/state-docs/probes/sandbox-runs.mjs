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
    expectedRules: ["DeliveredIsPrefix", "AbandonedIsOwed"],
    mutate: both(off("CheckLink"), only("stale")),
  },
  {
    document,
    name: "A table that takes frames of any command epoch",
    expectedRules: ["DeliveredIsPrefix", "AbandonedIsOwed"],
    mutate: both(off("CheckEpoch"), only("stale")),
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
    mutate: both(off("BudgetBeforeLost"), only("budget")),
  },
  {
    document,
    name: "A table that takes input past the unacked bound",
    expectedRules: ["UnackedInputBounded"],
    mutate: both(off("BoundInput"), only("input")),
  },
  {
    document,
    name: "A table that takes an end after the run ended",
    expectedRules: ["EndAbsorbs"],
    mutate: both(off("AbsorbEnd"), scope(`scenario = "input" /\\ ends <= 2`)),
  },
  {
    document,
    name: "A hub that routes a launch to the newest connection of the key",
    expectedRules: ["LostOnlyWhenUnheld"],
    mutate: both(off("RouteByLink"), only("redial")),
  },
  {
    document,
    name: "A table that forgets the stop an abandoned run is owed",
    expectedRules: ["AbandonedIsOwed"],
    mutate: off("OweStop"),
  },
  {
    document,
    name: "A table that forgets an owed stop once it sent it",
    expectedRules: ["AbandonedIsOwed"],
    mutate: both(off("KeepOwed"), only("unanswered")),
  },
  {
    document,
    name: "A table that gives up a launch no adopted link can take",
    expectedRules: ["LostOnlyWhenUnheld"],
    mutate: both(off("QueueLaunch"), only("redial")),
  },
  {
    document,
    name: "A table that gives up a launch the hub refused while a snapshot holds the runs",
    expectedRules: ["LostOnlyWhenUnheld"],
    mutate: both(off("QueueLaunch"), only("held")),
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
  {
    document,
    name: "Witness: a stop left unanswered ends the run past its deadline",
    expectedRules: ["Witness"],
    mutate: witness("NoUnanswered"),
  },
  {
    document,
    name: "Witness: the owed stop reaches the runner on the next adopt",
    expectedRules: ["Witness"],
    mutate: witness("NoOwedStop"),
  },
  {
    document,
    name: "Witness: a launch waits queued for the next adopt or tick",
    expectedRules: ["Witness"],
    mutate: witness("NoQueued"),
  },
  {
    document,
    name: "Witness: an owed stop the hub did not route stays owed",
    expectedRules: ["Witness"],
    mutate: witness("NoLostStop"),
  },
  {
    document,
    name: "Witness: a launch the hub refused is sent again by the tick",
    expectedRules: ["Witness"],
    mutate: witness("NoResend"),
  },
]
