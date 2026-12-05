const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const witness = (spec, claim) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

export const probes = [
  {
    document: "gateway-egress-ledger-hold",
    name: "Admit, settle and reconcile without checking the hold",
    expectedRules: ["OneEndPerPermit"],
    mutate: (spec) => replaceOnce(spec, "\nFence == TRUE", "\nFence == FALSE"),
  },
  {
    document: "gateway-egress-ledger-hold",
    name: "Take a lapsed own hold back and keep serving",
    expectedRules: ["NoOrphanUnderLiveHold"],
    mutate: (spec) => replaceOnce(spec, "\nNoRetake == TRUE", "\nNoRetake == FALSE"),
  },
  {
    document: "gateway-egress-ledger-hold",
    name: "Write no row after an admit whose answer was lost",
    expectedRules: ["NoOrphanUnderLiveHold"],
    mutate: (spec) =>
      replaceOnce(spec, "\nSettleLostAdmit == TRUE", "\nSettleLostAdmit == FALSE"),
  },
  {
    document: "gateway-egress-ledger-hold",
    name: "Witness: a successor forfeits a permit an earlier process admitted",
    expectedRules: ["Witness"],
    mutate: (spec) => witness(spec, '~(\\E i \\in Ids : state[i].at = "forfeit")'),
  },
  {
    document: "gateway-egress-ledger-hold",
    name: "Witness: a permit settles",
    expectedRules: ["Witness"],
    mutate: (spec) => witness(spec, '~(\\E i \\in Ids : state[i].at = "settled")'),
  },
]
