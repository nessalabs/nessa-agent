const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (claim) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

const document = "gateway-sandbox-egress-refresh"

export const probes = [
  {
    document,
    name: "Send a turn's input without waiting for its refresh",
    expectedRules: ["InputAfterItsPolicy"],
    mutate: off("HoldInput"),
  },
  {
    document,
    name: "Let any landed refresh release the turn that waits",
    expectedRules: ["InputAfterItsPolicy"],
    mutate: off("ForItsTurn"),
  },
  {
    document,
    name: "Send a derivation whatever revision the connection holds",
    expectedRules: ["PolicyNeverGoesBack"],
    mutate: off("DropStale"),
  },
  {
    document,
    name: "Send a derivation started for an earlier connection",
    expectedRules: ["PolicyNeverGoesBack"],
    mutate: off("OwnConnection"),
  },
  {
    document,
    name: "Keep a turn released when its runner is adopted on a new connection",
    expectedRules: ["InputAfterItsPolicy"],
    mutate: off("Rearm"),
  },
  {
    document,
    name: "Skip a refresh by comparing less than a derivation reads",
    expectedRules: ["InputAfterItsPolicy"],
    mutate: off("CompareAll"),
  },
  {
    document,
    name: "Witness: a second turn's input is sent",
    expectedRules: ["Witness"],
    mutate: witness("sent < 2"),
  },
  {
    document,
    name: "Witness: a refresh is asked again after a dropped connection",
    expectedRules: ["Witness"],
    mutate: witness("~(conn = 1 /\\ owed /\\ ~asked /\\ revision = 0 /\\ turn > 0)"),
  },
]
