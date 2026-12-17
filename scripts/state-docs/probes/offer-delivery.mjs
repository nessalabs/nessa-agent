const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "enterprise-offer-delivery"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "Forget a withdrawal once its offer is gone",
    expectedRules: ["NoWithdrawnOfferLive"],
    mutate: off("KeepMark"),
  },
  {
    document,
    name: "Drop a withdrawal that arrives before its offer",
    expectedRules: ["NoWithdrawnOfferLive"],
    mutate: off("MarkEarly"),
  },
  {
    document,
    name: "Forget the offers a finished leave ends",
    expectedRules: ["NoWithdrawnOfferLive"],
    mutate: off("MarkOnLeave"),
  },
  {
    document,
    name: "Witness: a newer offer goes live after a withdrawal",
    expectedRules: ["Witness"],
    mutate: witness("NoNewerOfferAfterEnd"),
  },
  {
    document,
    name: "Witness: X joins again after a leave ended the offer it still shares",
    expectedRules: ["Witness"],
    mutate: witness("NoRejoinAfterLeaveEnded"),
  },
]
