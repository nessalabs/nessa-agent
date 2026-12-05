const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const scope = (text) => (spec) =>
  replaceOnce(spec, "\nControlScope == TRUE", `\nControlScope == ${text}`)
const both = (first, second) => (spec) => second(first(spec))
const witness = (claim) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

export const probes = [
  {
    document: "gateway-sandbox-lifecycle",
    name: "A runner that adopts any epoch it is sent",
    expectedRules: ["OneRunAtATime"],
    mutate: off("AdoptOnlyUp"),
  },
  {
    document: "gateway-sandbox-lifecycle",
    name: "A runner that adopts a new epoch but leaves older runs running",
    expectedRules: ["OneRunAtATime"],
    mutate: off("KillOnAdopt"),
  },
  {
    document: "gateway-sandbox-lifecycle",
    name: "The leader commits an output whatever its command epoch",
    expectedRules: ["CommitFromCurrentRun"],
    mutate: both(off("OutputEpochChecked"), scope("Cardinality(log) <= 3")),
  },
  {
    document: "gateway-sandbox-lifecycle",
    name: "Sleep without committing a snapshot first",
    expectedRules: ["CommittedWorkKept"],
    mutate: off("SnapshotBeforeStop"),
  },
  {
    document: "gateway-sandbox-lifecycle",
    name: "A new leader re-attaches a sandbox whose stop was recorded",
    expectedRules: ["NoStopUnderLiveRun"],
    mutate: both(off("FinishRecordedStop"), scope("Cardinality(log) <= 3")),
  },
  {
    document: "gateway-sandbox-lifecycle",
    name: "Every wake reuses one instance name",
    expectedRules: ["NoStopUnderLiveRun"],
    mutate: off("NewGenPerWake"),
  },
  {
    document: "gateway-sandbox-lifecycle",
    name: "Witness: an output is committed",
    expectedRules: ["Witness"],
    mutate: witness("NoCommit"),
  },
  {
    document: "gateway-sandbox-lifecycle",
    name: "Witness: a run adopted after a leader change commits output",
    expectedRules: ["Witness"],
    mutate: witness("NoAdoptedCommit"),
  },
  {
    document: "gateway-sandbox-lifecycle",
    name: "Witness: the second turn runs on a woken generation",
    expectedRules: ["Witness"],
    mutate: witness("NoRunAfterSleep"),
  },
  {
    document: "gateway-sandbox-lifecycle",
    name: "Witness: the deposed leader's stop lands after the leader change",
    expectedRules: ["Witness"],
    mutate: witness("NoLateZombieStop"),
  },
  {
    document: "gateway-sandbox-lost-wake",
    name: "The leader accepts a hello from any running instance",
    expectedRules: ["CommitFromCurrentRun"],
    mutate: both(off("HelloChecksGen"), scope('scenario = "lost" /\\ epoch <= 1')),
  },
  {
    document: "gateway-sandbox-lost-wake",
    name: "Witness: an abandoned wake comes up late beside the serving generation",
    expectedRules: ["Witness"],
    mutate: witness("NoLateOrphan"),
  },
  {
    document: "gateway-sandbox-lost-wake",
    name: "Witness: an output is committed after a lost wake",
    expectedRules: ["Witness"],
    mutate: witness("NoCommit"),
  },
  {
    document: "gateway-sandbox-lost-wake",
    name: "Name instance keys by generation only, so a restore that rolls the counter back asks for a destroyed key",
    expectedRules: ["NoRetiredKeyAsked"],
    mutate: off("KeyHasIncarnation"),
  },
  {
    document: "gateway-sandbox-lost-wake",
    name: "Witness: the sandbox wakes again after a restore",
    expectedRules: ["Witness"],
    mutate: witness("NoWakeAfterRestore"),
  },
]
