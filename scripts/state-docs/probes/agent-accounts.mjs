const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const flip = (spec, flag) => replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)

const baseScope = [
  "\nControlScope ==",
  "  /\\ crashes <= 1",
  '  /\\ (crashes = 0 \\/ rpc = "Idle")',
  '  /\\ (crashes = 0 \\/ lpc[Status] = "Idle")',
  '  /\\ (rpc = "Idle" \\/ lpc[Status] = "Idle")',
  '  /\\ (starting \\/ lpc[Harness] # "Lost")',
  '  /\\ (starting \\/ lpc[Eraser] # "Lost" \\/ (lpc[Harness] \\in {"Idle", "Ended"} /\\ add[Acct2] \\in {"Idle", "Committed"} /\\ rm[Acct2] = "Idle"))',
].join("\n")

const scope = (spec, bound) => replaceOnce(spec, baseScope, `\nControlScope == ${bound}`)

const noCrash = "crashes = 0"
const noRename = 'rpc = "Idle"'
const noStatus = 'lpc[Status] = "Idle"'
const steady = `${noCrash} /\\ ${noStatus}`
const quiet = `${noCrash} /\\ ${noRename} /\\ ${noStatus}`
const restart = `crashes <= 1 /\\ ${noRename} /\\ ${noStatus}`
const noLateLogin = `${restart} /\\ ~(rm[Acct1] = "Removed" /\\ crashes = 1)`

const safetyOnly = (spec) =>
  replaceOnce(
    spec,
    '\nRemovalCompletes ==\n  \\A a \\in Accts : rm[a] = "Waiting" ~> rm[a] = "Removed"',
    "\nRemovalCompletes == []TypeOK",
  )

const witness = (spec, claim) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

const document = "gateway-agent-accounts"

export const probes = [
  {
    document,
    name: "Check the account is active, then take the lease in a later step",
    expectedRules: ["LeaseOnlyFromActive"],
    mutate: (spec) => scope(flip(spec, "AtomicLease"), quiet),
  },
  {
    document,
    name: "Open the eraser without the admission a turn goes through",
    expectedRules: ["CleanupOnlyWithoutProcesses"],
    mutate: (spec) => scope(flip(spec, "OneAdmission"), steady),
  },
  {
    document,
    name: "Let a status check open the folder of any account id it was given",
    expectedRules: ["NoProcessOnGoneFolder"],
    mutate: (spec) => scope(flip(spec, "StatusAdmission"), `${noCrash} /\\ ${noRename}`),
  },
  {
    document,
    name: "Check the account for the next turn, then go busy in a later step",
    expectedRules: ["LeaseOnlyFromActive"],
    mutate: (spec) => scope(flip(spec, "SubmissionLock"), quiet),
  },
  {
    document,
    name: "Log out and delete the folder without waiting for leases",
    expectedRules: ["FolderGoneOnlyWithoutLeases"],
    mutate: (spec) => scope(flip(spec, "WaitLeases"), steady),
  },
  {
    document,
    name: "Forget an older run's group the start could not confirm ended",
    expectedRules: ["CleanupOnlyWithoutProcesses"],
    mutate: (spec) => scope(flip(spec, "HoldUnconfirmed"), restart),
  },
  {
    document,
    name: "Delete the record of a process whose lease a stop dropped while it ran",
    expectedRules: ["CleanupOnlyWithoutProcesses"],
    mutate: (spec) => scope(flip(spec, "KeepOnStop"), restart),
  },
  {
    document,
    name: "Trust that harnesses from before a restart exit by themselves",
    expectedRules: ["RemovalNeverStuck"],
    mutate: (spec) => safetyOnly(scope(flip(spec, "ReapOld"), restart)),
  },
  {
    document,
    name: "Wait for idle harnesses to end by themselves instead of suspending them",
    expectedRules: ["RemovalNeverStuck"],
    mutate: (spec) => safetyOnly(scope(flip(spec, "SuspendIdle"), steady)),
  },
  {
    document,
    name: "Suspend every idle harness of the agent, not only those on the removed account",
    expectedRules: ["OtherAccountUntouched"],
    mutate: (spec) => scope(flip(spec, "PerAccount"), steady),
  },
  {
    document,
    name: "Commit the row before making the folder",
    expectedRules: ["ActiveRowHasFolder"],
    mutate: (spec) => scope(flip(spec, "FolderFirst"), quiet),
  },
  {
    document,
    name: "Remove the default account like any other",
    expectedRules: ["DefaultNeverRemoved"],
    mutate: (spec) => scope(flip(spec, "ProtectDefault"), quiet),
  },
  {
    document,
    name: "Rename without comparing the revision it read",
    expectedRules: ["RenameSawCurrent"],
    mutate: (spec) => scope(flip(spec, "CheckRevision"), steady),
  },
  {
    document,
    name: "Add or rename without checking the label is free",
    expectedRules: ["LabelsUnique"],
    mutate: (spec) => scope(flip(spec, "LabelCheck"), steady),
  },
  {
    document,
    name: "Serve before the start sweep, so the sweep may run later",
    expectedRules: ["ActiveRowHasFolder"],
    mutate: (spec) => scope(flip(spec, "SweepAtStart"), noLateLogin),
  },
  {
    document,
    name: "Finish a removal without sweeping its folder path again",
    expectedRules: ["GoneFolderSwept"],
    mutate: (spec) => scope(flip(spec, "SweepAfterRemoval"), quiet),
  },
  {
    document,
    name: "Sweep every account folder that has no row after a removal",
    expectedRules: ["ActiveRowHasFolder"],
    mutate: (spec) => scope(flip(spec, "SweepOwnPath"), quiet),
  },
  {
    document,
    name: "Witness: a removal suspends the idle harness on its account, then completes",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(spec, '~(rm[Acct2] = "Removed" /\\ lpc[Harness] = "Suspended")'),
  },
  {
    document,
    name: "Witness: one account is removed while a harness on the other runs",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(spec, '~(rm[Acct1] = "Removed" /\\ lpc[Harness] \\in {"Busy", "Warm"})'),
  },
  {
    document,
    name: "Witness: a removal waits for the eraser's lease",
    expectedRules: ["Witness"],
    mutate: (spec) => witness(spec, '~(rm[Acct1] = "Waiting" /\\ lpc[Eraser] = "Busy")'),
  },
  {
    document,
    name: "Witness: a removal waits for a status check's lease",
    expectedRules: ["Witness"],
    mutate: (spec) => witness(spec, '~(rm[Acct2] = "Waiting" /\\ lpc[Status] = "Busy")'),
  },
  {
    document,
    name: "Witness: the gateway serves while a group from before the restart is not yet confirmed gone",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(spec, '~(crashes = 1 /\\ ~starting /\\ lpc[Eraser] = "Lost")'),
  },
  {
    document,
    name: "Witness: the start ends a harness from before the restart, then a removal completes",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        '~(crashes = 1 /\\ lpc[Harness] = "Ended" /\\ rm[Acct2] = "Removed")',
      ),
  },
  {
    document,
    name: "Witness: a terminal sign-in makes the folder of a removed account again",
    expectedRules: ["Witness"],
    mutate: (spec) => witness(spec, '~(rm[Acct2] = "Deleted" /\\ folder[Acct2])'),
  },
  {
    document,
    name: "Witness: a crash leaves an orphan folder, the start sweeps it, and another account is added",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        '~(\\E a \\in Accts : add[a] = "Swept" /\\ ~folder[a] /\\ \\E b \\in Accts : row[b] = "Active")',
      ),
  },
  {
    document,
    name: "Witness: a rename is applied and the eraser runs on the renamed account",
    expectedRules: ["Witness"],
    mutate: (spec) => witness(spec, '~(ranswer = "applied" /\\ lpc[Eraser] = "Busy")'),
  },
]
