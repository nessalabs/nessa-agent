const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const scope = (text) => (spec) =>
  replaceOnce(spec, "\nControlScope == TRUE", `\nControlScope == ${text}`)
const both = (first, second) => (spec) => second(first(spec))
const witness = (claim) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

const reset = scope('scenario = "reset"')
const destroy = scope('scenario = "destroy"')

export const probes = [
  {
    document: "gateway-sandbox-controller",
    name: "Commit a snapshot answer whenever the record is awake, whatever revision it was asked at",
    expectedRules: ["ResetForgets"],
    mutate: both(off("SnapshotAtRevision"), reset),
  },
  {
    document: "gateway-sandbox-controller",
    name: "Accept a hello from any running instance and run on any accepted connection",
    expectedRules: ["CommittedWorkKept"],
    mutate: both(off("AcceptOnlyRecordKey"), scope('scenario = "reset" /\\ snapq = {}')),
  },
  {
    document: "gateway-sandbox-controller",
    name: "Remove a destroyed sandbox's record, so a late wake starts again at generation 1",
    expectedRules: ["NoRetiredKeyAsked", "NoWakeAfterDelete"],
    mutate: both(off("TombstoneOnDestroy"), destroy),
  },
  {
    document: "gateway-sandbox-controller",
    name: "Witness: a turn after a reset runs on a fresh disk",
    expectedRules: ["Witness"],
    mutate: both(witness("NoRunAfterReset"), reset),
  },
  {
    document: "gateway-sandbox-controller",
    name: "Witness: a sleep commits a snapshot",
    expectedRules: ["Witness"],
    mutate: both(witness("NoSleepCommitted"), reset),
  },
  {
    document: "gateway-sandbox-controller",
    name: "Witness: the reset generation's instance is still up after the reset",
    expectedRules: ["Witness"],
    mutate: both(witness("NoLateHelloAfterReset"), reset),
  },
  {
    document: "gateway-sandbox-controller-restore",
    name: "Wake a restored record under the incarnation it was written in",
    expectedRules: ["NoRetiredKeyAsked"],
    mutate: off("RollForwardStore"),
  },
  {
    document: "gateway-sandbox-controller-restore",
    name: "Witness: the sandbox wakes again after a restore",
    expectedRules: ["Witness"],
    mutate: witness("NoWakeAfterRestore"),
  },
  {
    document: "gateway-sandbox-controller-lost",
    name: "Accept a returning runner's hello without writing the record",
    expectedRules: ["CommittedWorkKept"],
    mutate: off("HelloTouches"),
  },
  {
    document: "gateway-sandbox-controller-lost",
    name: "Start runs while the leader awaits the connection's snapshot",
    expectedRules: ["CommittedWorkKept"],
    mutate: off("RunsWaitForSnapshot"),
  },
  {
    document: "gateway-sandbox-controller-lost",
    name: "Put a lost runner's stopped instance to sleep without snapshotting its disk",
    expectedRules: ["CommittedWorkKept"],
    mutate: off("SnapshotHaltedDisk"),
  },
  {
    document: "gateway-sandbox-controller-lost",
    name: "Witness: a lost runner's sandbox goes to sleep with a snapshot",
    expectedRules: ["Witness"],
    mutate: witness("NoLostRunnerSleeps"),
  },
  {
    document: "gateway-sandbox-controller-forfeit",
    name: "Give a generation up whenever its record is awake, whatever revision its runner was found lost at",
    expectedRules: ["ForfeitOnlyLost"],
    mutate: off("ForfeitAtRevision"),
  },
  {
    document: "gateway-sandbox-controller-forfeit",
    name: "Accept a returning runner's hello without writing the record, where only the runner can snapshot",
    expectedRules: ["ForfeitOnlyLost"],
    mutate: off("HelloTouches"),
  },
  {
    document: "gateway-sandbox-controller-forfeit",
    name: "Witness: a chat wakes again after its lost generation was given up",
    expectedRules: ["Witness"],
    mutate: witness("NoWakeAfterForfeit"),
  },
]
