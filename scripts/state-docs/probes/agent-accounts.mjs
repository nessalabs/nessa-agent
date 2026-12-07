const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const flip = (spec, flag) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)

const scope = (spec, bound) =>
  replaceOnce(spec, "\nControlScope == crashes <= 1", `\nControlScope == ${bound}`)

const noCrash = "crashes = 0"
const noRename = 'rpc = "Idle"'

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
    mutate: (spec) => scope(flip(spec, "AtomicLease"), noCrash),
  },
  {
    document,
    name: "Open the eraser without the admission a turn goes through",
    expectedRules: ["CleanupOnlyWithoutProcesses"],
    mutate: (spec) => scope(flip(spec, "OneAdmission"), noCrash),
  },
  {
    document,
    name: "Log out and delete the folder without waiting for leases",
    expectedRules: ["FolderGoneOnlyWithoutLeases"],
    mutate: (spec) => scope(flip(spec, "WaitLeases"), noCrash),
  },
  {
    document,
    name: "Carry on a removal after a restart without waiting for harnesses from before it",
    expectedRules: ["CleanupOnlyWithoutProcesses"],
    mutate: (spec) => scope(flip(spec, "UseEvidence"), `crashes <= 1 /\\ ${noRename}`),
  },
  {
    document,
    name: "Wait for idle harnesses to end by themselves instead of suspending them",
    expectedRules: ["RemovalNeverStuck"],
    mutate: (spec) => safetyOnly(scope(flip(spec, "SuspendIdle"), noCrash)),
  },
  {
    document,
    name: "Suspend every idle harness of the agent, not only those on the removed account",
    expectedRules: ["OtherAccountUntouched"],
    mutate: (spec) => scope(flip(spec, "PerAccount"), noCrash),
  },
  {
    document,
    name: "Commit the row before making the folder",
    expectedRules: ["ActiveRowHasFolder"],
    mutate: (spec) => scope(flip(spec, "FolderFirst"), noCrash),
  },
  {
    document,
    name: "Remove the default account like any other",
    expectedRules: ["DefaultNeverRemoved"],
    mutate: (spec) => scope(flip(spec, "ProtectDefault"), noCrash),
  },
  {
    document,
    name: "Rename without comparing the revision it read",
    expectedRules: ["RenameSawCurrent"],
    mutate: (spec) => scope(flip(spec, "CheckRevision"), noCrash),
  },
  {
    document,
    name: "Add or rename without checking the label is free",
    expectedRules: ["LabelsUnique"],
    mutate: (spec) => scope(flip(spec, "LabelCheck"), noCrash),
  },
  {
    document,
    name: "Serve before the start sweep, so the sweep may run later",
    expectedRules: ["ActiveRowHasFolder"],
    mutate: (spec) => scope(flip(spec, "SweepAtStart"), `crashes <= 1 /\\ ${noRename}`),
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
    mutate: (spec) =>
      witness(spec, '~(rm[Acct1] = "Waiting" /\\ lpc[Eraser] = "Busy")'),
  },
  {
    document,
    name: "Witness: after a restart a removal waits for a harness from before it, with no lease left",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        '~(rm[Acct2] = "Waiting" /\\ ~starting /\\ lpc[Harness] = "Lost" /\\ ~Leased(Acct2))',
      ),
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
    mutate: (spec) =>
      witness(spec, '~(ranswer = "applied" /\\ lpc[Eraser] = "Busy")'),
  },
]
