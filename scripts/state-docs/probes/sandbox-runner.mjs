const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const scope = (text) => (spec) =>
  replaceOnce(spec, "\nControlScope == TRUE", `\nControlScope == ${text}`)
const both = (first, second) => (spec) => second(first(spec))
const witness = (claim) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)
const only = (name) => scope(`scenario = "${name}"`)

const document = "gateway-sandbox-runner"

export const probes = [
  {
    document,
    name: "A runner that adopts any store incarnation",
    expectedRules: ["AdoptOnlyBoot"],
    mutate: both(off("AdoptChecksIncarnation"), only("foreign")),
  },
  {
    document,
    name: "A runner that adopts any epoch it is sent",
    expectedRules: ["AdoptionNeverFalls"],
    mutate: both(off("AdoptOnlyUp"), only("term")),
  },
  {
    document,
    name: "A runner that adopts a new epoch but leaves older runs running",
    expectedRules: ["NoLiveRunBelowAdopted"],
    mutate: both(off("KillOnAdopt"), only("term")),
  },
  {
    document,
    name: "A runner that takes a launch from any connection at any epoch",
    expectedRules: ["NoLiveRunBelowAdopted"],
    mutate: both(off("LaunchAtAdoptedEpoch"), only("term")),
  },
  {
    document,
    name: "A runner that launches while a run is live",
    expectedRules: ["AtMostOneLiveRun"],
    mutate: both(both(off("OneLiveRun"), off("HomeHeldUntilGone")), only("term")),
  },
  {
    document,
    name: "A runner that frees a run's uid when it asks for the kill",
    expectedRules: ["UidNeverShared"],
    mutate: both(
      both(off("UidHeldUntilGone"), off("HeldByProcesses")),
      both(off("HomeHeldUntilGone"), only("term")),
    ),
  },
  {
    document,
    name: "A runner that frees a uid when its run is gone though a process survived",
    expectedRules: ["UidNeverShared"],
    mutate: both(off("HeldByProcesses"), only("survive")),
  },
  {
    document,
    name: "A runner that starts a sweep of a quarantined uid every tick",
    expectedRules: ["SweepOnlyKillsTheGone"],
    mutate: both(off("OneSweepInFlight"), only("survive")),
  },
  {
    document,
    name: "A runner that takes a turn while the last one is still being killed",
    expectedRules: ["HomeNeverShared"],
    mutate: both(off("HomeHeldUntilGone"), only("term")),
  },
  {
    document,
    name: "A runner that sends whatever output a process writes",
    expectedRules: ["OutputOnlyAtAdopted"],
    mutate: both(off("DropStaleOutput"), only("term")),
  },
  {
    document,
    name: "A runner that keeps a run whatever it holds unacked",
    expectedRules: ["UnackedBounded"],
    mutate: both(off("UnackedBound"), only("stream")),
  },
  {
    document,
    name: "A runner that snapshots while a process lives",
    expectedRules: ["SnapshotQuiet"],
    mutate: both(
      off("QuiesceForSnapshot"),
      scope(`scenario = "stream" /\\ run[2].st = "none"`),
    ),
  },
  {
    document,
    name: "Witness: a second leader's adopt is taken",
    expectedRules: ["Witness"],
    mutate: witness("NoAdoptionAfterChange"),
  },
  {
    document,
    name: "Witness: the runner exits on a foreign incarnation",
    expectedRules: ["Witness"],
    mutate: witness("NoForeignExit"),
  },
  {
    document,
    name: "Witness: a run is killed past the bound",
    expectedRules: ["Witness"],
    mutate: witness("NoBoundKill"),
  },
  {
    document,
    name: "Witness: a uid is used by two runs one after the other",
    expectedRules: ["Witness"],
    mutate: witness("NoUidReuse"),
  },
  {
    document,
    name: "Witness: a snapshot is taken",
    expectedRules: ["Witness"],
    mutate: witness("NoSnapshot"),
  },
]
