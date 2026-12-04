const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const witness = (claim) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

export const probes = [
  {
    document: "gateway-leader-stores",
    name: "A store commits a write without checking its fence",
    expectedRules: ["CommitsMonotone"],
    mutate: (spec) => replaceOnce(spec, "\nFenceChecked == TRUE", "\nFenceChecked == FALSE"),
  },
  {
    document: "gateway-leader-stores",
    name: "The outbox recovers Sending rows before its fence is raised",
    expectedRules: ["NoOrphanSending"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nRecoverAfterRaise == TRUE", "\nRecoverAfterRaise == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == session = "live"',
      ),
  },
  {
    document: "gateway-leader-stores",
    name: "A POST goes out before its Sending row is committed",
    expectedRules: ["PostFollowsCommit"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nPostAfterCommit == TRUE", "\nPostAfterCommit == FALSE"),
        "\nControlScope == TRUE",
        '\nControlScope == session = "live"',
      ),
  },
  {
    document: "gateway-leader-stores",
    name: "Witness: a zombie's write is refused",
    expectedRules: ["Witness"],
    mutate: witness("NoRefusal"),
  },
  {
    document: "gateway-leader-stores",
    name: "Witness: a zombie's POST lands after its row was recovered",
    expectedRules: ["Witness"],
    mutate: witness("NoLatePost"),
  },
  {
    document: "gateway-leader-stores",
    name: "Witness: recovery turns a Sending row into Unknown",
    expectedRules: ["Witness"],
    mutate: witness("NoUnknown"),
  },
  {
    document: "gateway-leader-stores",
    name: "Witness: a successor revokes a session beside a zombie",
    expectedRules: ["Witness"],
    mutate: witness("NoRevokeBesideZombie"),
  },
]
