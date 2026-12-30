const document = "sdk-what-a-saved-permission-covers"

const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "Always on one command covers every command",
    expectedRules: ["UnaskedOnlyWhereChosen"],
    mutate: off("OwnReachOnly"),
  },
  {
    document,
    name: "A rule saved before rules were narrow is kept",
    expectedRules: ["UnaskedOnlyWhereChosen", "PushAlwaysAsks"],
    mutate: off("BroadDropped"),
  },
  {
    document,
    name: "Always is saved for a push",
    expectedRules: ["PushAlwaysAsks"],
    mutate: off("PushRefused"),
  },
  {
    document,
    name: "Always is read before never",
    expectedRules: ["NeverWins"],
    mutate: off("NeverFirst"),
  },
  {
    document,
    name: "Never needs every file of a call",
    expectedRules: ["NeverWins"],
    mutate: off("NeverMeetsAnyPlace"),
  },
  {
    document,
    name: "Always is enough on one file of a call",
    expectedRules: ["UnaskedOnlyWhereChosen"],
    mutate: off("AlwaysNeedsEveryPlace"),
  },
  {
    document,
    name: "Silence allows a read that was not understood",
    expectedRules: ["NeverWins"],
    mutate: off("SilenceNeedsWhole"),
  },
  {
    document,
    name: "A chosen command goes through without asking in some run",
    expectedRules: ["Witness"],
    mutate: witness('last.how # "Unasked"'),
  },
]
