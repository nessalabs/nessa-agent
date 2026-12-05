const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (claim) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

export const probes = [
  {
    document: "gateway-sandbox-provider-key",
    name: "A provider that makes a second machine with a name in use",
    expectedRules: ["AtMostOneLive", "AnswersAgree"],
    mutate: off("NameUnique"),
  },
  {
    document: "gateway-sandbox-provider-key",
    name: "A create that answers its new machine without listing the key again",
    expectedRules: ["NoCreateAfterRetire", "AnswersAgree"],
    mutate: off("CheckAfterPost"),
  },
  {
    document: "gateway-sandbox-provider-key",
    name: "Witness: a create answers a machine",
    expectedRules: ["Witness"],
    mutate: witness("NoAnswer"),
  },
  {
    document: "gateway-sandbox-provider-key",
    name: "Witness: a create after the destroy answers retired",
    expectedRules: ["Witness"],
    mutate: witness("NoRetired"),
  },
  {
    document: "gateway-sandbox-provider-key",
    name: "Witness: a create meets a taken name",
    expectedRules: ["Witness"],
    mutate: witness("NoConflict"),
  },
]
