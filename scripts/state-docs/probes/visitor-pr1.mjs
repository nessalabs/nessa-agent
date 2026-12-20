const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)
const safetyOnlyAgeTimer = (spec) =>
  replaceOnce(
    spec,
    '\nEndsInTime == (session = "live" /\\ ~Ok) ~> (session = "ended" \\/ Ok)',
    "\nEndsInTime == []TypeOK",
  )
const both = (first, second) => (spec) => second(first(spec))

const endRace = "enterprise-visitor-end-race"
const windows = "enterprise-visitor-windows"
const ageTimer = "enterprise-visitor-age-timer"
const gateCache = "enterprise-visitor-gate-cache"

export const probes = [
  {
    document: endRace,
    name: "Writer wakes sweep before committing its write",
    expectedRules: ["NoSessionPastSweep", "NoRescue"],
    mutate: off("WriteThenWake"),
  },
  {
    document: endRace,
    name: "Sweep reads sessions outside the roster lock",
    expectedRules: ["NoSessionPastSweep", "NoRescue"],
    mutate: off("SweepLocked"),
  },
  {
    document: endRace,
    name: "Gate skips fact check on calls",
    expectedRules: ["NoActOnRemovedFact"],
    mutate: off("GateCalls"),
  },
  {
    document: endRace,
    name: "Gate skips fact check on pushes",
    expectedRules: ["NoActOnRemovedFact"],
    mutate: off("GatePushes"),
  },
  {
    document: endRace,
    name: "Gate records a second end when denying a frame",
    expectedRules: ["EndedOnce"],
    mutate: off("GateRecordsNoEnd"),
  },
  {
    document: endRace,
    name: "Refresh moves a live session onto a newer offer revision",
    expectedRules: ["NoRescue"],
    mutate: off("RefreshKeepsDial"),
  },
  {
    document: endRace,
    name: "Sweep names the cause from later facts instead of what it read",
    expectedRules: ["RecordedCauseWasRead"],
    mutate: off("CauseFromRead"),
  },
  {
    document: endRace,
    name: "Witness: a session ends from offer withdrawal",
    expectedRules: ["Witness"],
    mutate: witness("NoOfferEnd"),
  },
  {
    document: endRace,
    name: "Witness: a session ends from view revocation",
    expectedRules: ["Witness"],
    mutate: witness("NoViewEnd"),
  },
  {
    document: endRace,
    name: "Witness: the gate denies a frame",
    expectedRules: ["Witness"],
    mutate: witness("NoDenied"),
  },
  {
    document: windows,
    name: "Forget newest statement when the last session on it ends",
    expectedRules: ["NewestSurvivesEnd", "NewestGroupsOnly", "DropsOlder"],
    mutate: off("KeepNewest"),
  },
  {
    document: windows,
    name: "Forget newest statement early before max lifetime",
    expectedRules: ["NewestSurvivesEnd", "NewestGroupsOnly", "DropsOlder"],
    mutate: off("KeepToMaxLife"),
  },
  {
    document: windows,
    name: "Admit visitors immediately after restart without warm-up",
    expectedRules: ["NewestGroupsOnly", "DropsOlder"],
    mutate: off("WarmUp"),
  },
  {
    document: windows,
    name: "Admit a statement older than the newest kept statement",
    expectedRules: ["DropsOlder"],
    mutate: off("RefuseOlder"),
  },
  {
    document: windows,
    name: "Use each window's own statement groups instead of the person's newest",
    expectedRules: ["NewestGroupsOnly"],
    mutate: off("PersonGroups"),
  },
  {
    document: windows,
    name: "Replace an existing window when a second window opens",
    expectedRules: ["WindowsIndependent"],
    mutate: off("PerWindow"),
  },
  {
    document: windows,
    name: "Witness: two windows stay live together",
    expectedRules: ["Witness"],
    mutate: witness("NotBothLive"),
  },
  {
    document: ageTimer,
    name: "Arm timer only on view apply instead of re-arming after sweep",
    expectedRules: ["NoSessionPastDeadline"],
    mutate: both(off("RearmAfterSweep"), safetyOnlyAgeTimer),
  },
  {
    document: ageTimer,
    name: "Re-arm timer from later clock instead of sweep read",
    expectedRules: ["NoSessionPastDeadline"],
    mutate: both(off("RearmFromRead"), safetyOnlyAgeTimer),
  },
  {
    document: ageTimer,
    name: "Witness: session ends when view ages past max age",
    expectedRules: ["Witness"],
    mutate: witness("NoAgedEnd"),
  },
  {
    document: ageTimer,
    name: "Witness: session ends when statement expires",
    expectedRules: ["Witness"],
    mutate: witness("NoExpiredEnd"),
  },
  {
    document: gateCache,
    name: "Read facts before reading the generation cached under",
    expectedRules: ["NoFrameAfterRaise"],
    mutate: off("GenFirst"),
  },
  {
    document: gateCache,
    name: "Raise generation before committing the fact write",
    expectedRules: ["NoFrameAfterRaise"],
    mutate: off("WriteThenRaise"),
  },
  {
    document: gateCache,
    name: "Serve cached allow after the generation raised",
    expectedRules: ["NoFrameAfterRaise"],
    mutate: off("CacheByGen"),
  },
  {
    document: gateCache,
    name: "Witness: gate denies after a raise",
    expectedRules: ["Witness"],
    mutate: witness("NoDenied"),
  },
]
