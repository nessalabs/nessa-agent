const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "enterprise-authority-leave-finish"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "Finish on the wake without checking the due time",
    expectedRules: ["NoFreshJoinedAtFinish"],
    mutate: off("GuardInDecide"),
  },
  {
    document,
    name: "Use a margin of 2S, one pairwise skew",
    expectedRules: ["NoFreshJoinedAtFinish"],
    mutate: off("MarginIs4S"),
  },
  {
    document,
    name: "Finish at the due time itself instead of strictly after it",
    expectedRules: ["NoFreshJoinedAtFinish"],
    mutate: off("StrictlyPast"),
  },
  {
    document,
    name: "Count the due time from the clock the leave was asked at, not one read under the write row",
    expectedRules: ["NoFreshJoinedAtFinish"],
    mutate: off("StampInWrite"),
  },
  {
    document,
    name: "Let a view read Joined between the due-time stamp and the commit",
    expectedRules: ["NoFreshJoinedAtFinish"],
    mutate: off("ViewsTakeRow"),
  },
  {
    document,
    name: "Stamp a view when it is signed instead of before its read",
    expectedRules: ["NoFreshJoinedAtFinish"],
    mutate: off("StampAtRead"),
  },
  {
    document,
    name: "Derive the due time from the finishing replica's maximum age",
    expectedRules: ["NoFreshJoinedAtFinish"],
    mutate: off("DueStamped"),
  },
  {
    document,
    name: "Let a replica without the lease finish",
    expectedRules: ["DeposedNeverFinishes"],
    mutate: off("FenceChecked"),
  },
  {
    document,
    name: "Stamp the due time again on a repeat leave",
    expectedRules: ["RepeatLeaveChangesNothing"],
    mutate: off("RepeatUnchanged"),
  },
  {
    document,
    name: "Commit a resent finish without checking the row is still Leaving",
    expectedRules: ["FinishedOnce"],
    mutate: off("CheckLeaving"),
  },
  {
    document,
    name: "Commit the leave under the smaller maximum age while the larger serves",
    expectedRules: ["NoFreshJoinedAtFinish"],
    mutate: off("LargestAgeCommits"),
  },
  {
    document,
    name: "Witness: a replica finishes after a crash and a rebuild",
    expectedRules: ["Witness"],
    mutate: witness("WitnessAfterRebuild"),
  },
  {
    document,
    name: "Witness: the second leader finishes",
    expectedRules: ["Witness"],
    mutate: witness("WitnessSecondLeader"),
  },
  {
    document,
    name: "Witness: a view read before the leave, signed late by a replica without the lease, is taken by the holder",
    expectedRules: ["Witness"],
    mutate: witness("WitnessLateSigned"),
  },
]
