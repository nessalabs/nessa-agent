const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (claim) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

const document = "gateway-sandbox-ec2-key"

export const probes = [
  {
    document,
    name: "An adapter that sends a fresh client token with each create",
    expectedRules: ["AtMostOneLive", "AnswersAgree"],
    mutate: off("TokenIsKey"),
  },
  {
    document,
    name: "A create that answers the instance EC2 names without reading its state",
    expectedRules: ["NoDeadAnswer"],
    mutate: off("ReturnedStateRead"),
  },
  {
    document,
    name: "A create that answers its new instance without listing the key again",
    expectedRules: ["NoCreateAfterRetire"],
    mutate: off("CheckAfterPost"),
  },
  {
    document,
    name: "Witness: a create answers an instance",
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
    name: "Witness: a create with other parameters is refused and still answers the instance",
    expectedRules: ["Witness"],
    mutate: witness("NoAnswerAfterMismatch"),
  },
  {
    document,
    name: "Witness: EC2 forgets the token of a terminated instance",
    expectedRules: ["Witness"],
    mutate: witness("NoForgottenToken"),
  },
]
