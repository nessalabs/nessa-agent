const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "enterprise-authority-rotation-audit"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "Rotate first and append the ask after",
    expectedRules: ["EveryRotationAttributed"],
    mutate: off("AskFirst"),
  },
  {
    document,
    name: "Never reconcile",
    expectedRules: ["EveryRotationAudited"],
    mutate: off("Reconcile"),
  },
  {
    document,
    name: "Name the reconciling operator on a settled rotation",
    expectedRules: ["InitiatorNeverInvented"],
    mutate: off("KeepAskInitiator"),
  },
  {
    document,
    name: "Let a deposed run append",
    expectedRules: ["DeposedNeverAudits"],
    mutate: off("AuditFenced"),
  },
  {
    document,
    name: "Witness: a run records its rotation",
    expectedRules: ["Witness"],
    mutate: witness("WitnessRecorded"),
  },
  {
    document,
    name: "Witness: a crashed run's rotation is settled against its ask",
    expectedRules: ["Witness"],
    mutate: witness("WitnessSettledAfterCrash"),
  },
  {
    document,
    name: "Witness: an ask with no rotation is settled deposed",
    expectedRules: ["Witness"],
    mutate: witness("WitnessDeposedAsk"),
  },
  {
    document,
    name: "Witness: two rotations end audited",
    expectedRules: ["Witness"],
    mutate: witness("WitnessTwoRotations"),
  },
]
