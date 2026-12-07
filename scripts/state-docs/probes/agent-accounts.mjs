const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const flip = (spec, flag) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)

const scope = (spec, bound) =>
  replaceOnce(spec, "\nControlScope == crashes <= 1", `\nControlScope == ${bound}`)

const noCrash = "crashes = 0"
const oneAccount = 'add[Acct2] = "Idle"'

const witness = (spec, claim) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

export const probes = [
  {
    document: "gateway-agent-accounts",
    name: "Check the account is active, then take the lease in a later step",
    expectedRules: ["LeaseOnlyFromActive"],
    mutate: (spec) => scope(flip(spec, "AtomicLease"), `${noCrash} /\\ ${oneAccount}`),
  },
  {
    document: "gateway-agent-accounts",
    name: "Log out and delete the folder without waiting for leases",
    expectedRules: ["FolderGoneOnlyWithoutLeases"],
    mutate: (spec) => scope(flip(spec, "WaitLeases"), noCrash),
  },
  {
    document: "gateway-agent-accounts",
    name: "Commit the row before making the folder",
    expectedRules: ["ActiveRowHasFolder"],
    mutate: (spec) => scope(flip(spec, "FolderFirst"), noCrash),
  },
  {
    document: "gateway-agent-accounts",
    name: "Remove the default account like any other",
    expectedRules: ["DefaultNeverRemoved"],
    mutate: (spec) => scope(flip(spec, "ProtectDefault"), `${noCrash} /\\ ${oneAccount}`),
  },
  {
    document: "gateway-agent-accounts",
    name: "Rename without comparing the revision it read",
    expectedRules: ["RenameSawCurrent"],
    mutate: (spec) => scope(flip(spec, "CheckRevision"), noCrash),
  },
  {
    document: "gateway-agent-accounts",
    name: "Add or rename without checking the label is free",
    expectedRules: ["LabelsUnique"],
    mutate: (spec) => scope(flip(spec, "LabelCheck"), noCrash),
  },
  {
    document: "gateway-agent-accounts",
    name: "Serve before the start sweep, so the sweep may run later",
    expectedRules: ["ActiveRowHasFolder"],
    mutate: (spec) => scope(flip(spec, "SweepAtStart"), `crashes <= 1 /\\ ${oneAccount}`),
  },
  {
    document: "gateway-agent-accounts",
    name: "Witness: a removal waits for a running launch, then completes",
    expectedRules: ["Witness"],
    mutate: (spec) => witness(spec, '~(waited /\\ rm[Acct1] = "Removed")'),
  },
  {
    document: "gateway-agent-accounts",
    name: "Witness: a crash leaves an orphan folder, the start sweeps it, and another account is added",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        '~(\\E a \\in Accts : add[a] = "Swept" /\\ ~folder[a] /\\ \\E b \\in Accts : row[b] = "Active")',
      ),
  },
  {
    document: "gateway-agent-accounts",
    name: "Witness: a rename is applied and a launch runs on the renamed account",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        '~(ranswer = "applied" /\\ \\E l \\in Launches : lpc[l] = "Running")',
      ),
  },
]
