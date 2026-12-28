const install = "host-remote-host-install"
const operation = "host-remote-remote-operation"

export const probes = [
  {
    document: install,
    name: "Let a machine that shares the home in (no machine check)",
    expectedRules: ["OneCall"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ st.machine = Machine(p)\n",
        '  /\\ (st.machine = Machine(p) \\/ (c = "prune" /\\ pc["a"] = "act.health"))\n',
      ),
  },
  {
    document: install,
    name: "Let a second call in on the owning machine (no host.lock)",
    expectedRules: ["OneCall"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ lock[Machine(p)] = None /\\ lock' = [lock EXCEPT ![Machine(p)] = p]\n",
        '  /\\ (lock[Machine(p)] = None \\/ (p = "c" /\\ pc["a"] = "act.health")) /\\ lock\' = [lock EXCEPT ![Machine(p)] = p]\n',
      ),
  },
  {
    document: install,
    name: "Update a namespace the desktop app manages",
    expectedRules: ["DesktopManagedUntouched"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ desk = "none"\n  /\\ lock[Machine(p)]',
        '  /\\ (desk = "none" \\/ (c = "activate" /\\ desk = "running"))\n  /\\ lock[Machine(p)]',
      ),
  },
  {
    document: install,
    name: "Start the desktop gateway while this install's gateway runs",
    expectedRules: ["OneWriter"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ desk = "stopped" /\\ svc.ver = None /\\ ns = None\n',
        '  /\\ desk = "stopped" /\\ ns = None\n',
      ),
  },
  {
    document: install,
    name: "Copy the data directory without the namespace flock",
    expectedRules: ["DataStepsExclusive"],
    mutate: (spec) =>
      spec
        .replace(
          '     ELSE IF desk = "running"\n     THEN Done(p) /\\ UNCHANGED <<svc, live, copy, ns, clash>>\n',
          "",
        )
        .replace("ELSE Take(p) /\\ copy' = live", "ELSE UNCHANGED ns /\\ copy' = live"),
  },
  {
    document: install,
    name: "Refuse insufficient_space and leave the gateway drained",
    expectedRules: ["DrainOwned"],
    mutate: (spec) =>
      spec.replace(
        "     THEN \\/ svc' = [svc EXCEPT !.drained = FALSE] /\\ Done(p)",
        "     THEN \\/ UNCHANGED svc /\\ Done(p)",
      ),
  },
  {
    document: install,
    name: "Prune a version the current symlink still names",
    expectedRules: ["CurrentStaged"],
    mutate: (spec) =>
      spec.replace(
        'IF v \\in {st.cur, st.prev, st.pend, link} /\\ dir[v] = "staged"',
        'IF v \\in {st.cur, st.prev, st.pend} /\\ dir[v] = "staged"',
      ),
  },
  {
    document: install,
    name: "Answer rolled back when the desktop gateway took the namespace",
    expectedRules: ["RollbackExact"],
    mutate: (spec) =>
      spec.replace("  /\\ seen' = IF ~Starts(link) THEN", "  /\\ seen' = IF FALSE THEN"),
  },
  {
    document: install,
    name: "Prune everything but current",
    expectedRules: ["PreviousKept", "PendingKept"],
    mutate: (spec) =>
      spec.replace(
        'IF v \\in {st.cur, st.prev, st.pend, link} /\\ dir[v] = "staged"',
        'IF v \\in {st.cur, link} /\\ dir[v] = "staged"',
      ),
  },
  {
    document: install,
    name: "Commit on any health answer, whichever gateway gave it",
    expectedRules: ["ActivatedRuns"],
    mutate: (spec) =>
      spec.replace(
        '       IF ans.gid = "ours" /\\ ans.ver = arg[p]\n',
        "       IF ans.ver = arg[p]\n",
      ),
  },
  {
    document: install,
    name: "Activate without the pending fence",
    expectedRules: ["SchemaMatches"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ IF st.pend = arg[p] /\\ dir[arg[p]] = "staged" /\\ link = st.cur /\\ live = st.cur\n',
        '  /\\ IF dir[arg[p]] = "staged" /\\ link = st.cur /\\ live = st.cur\n',
      ),
  },
  {
    document: install,
    name: "Activate over a store a rollback left half done",
    expectedRules: ["DataKept"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ IF st.pend = arg[p] /\\ dir[arg[p]] = "staged" /\\ link = st.cur /\\ live = st.cur\n',
        '  /\\ IF st.pend = arg[p] /\\ dir[arg[p]] = "staged" /\\ link = st.cur\n',
      ),
  },
  {
    document: install,
    name: "Rename the copy in before pointing current back",
    expectedRules: ["DataKept"],
    mutate: (spec) =>
      spec
        .replace(
          '/\\ Touch\n          /\\ Go(p, "act.relink")',
          '/\\ Touch\n          /\\ Go(p, "act.copyin")',
        )
        .replace(
          '  /\\ link\' = from[p].cur /\\ Go(p, "act.copyin")',
          '  /\\ link\' = from[p].cur /\\ Go(p, "act.back")',
        )
        .replace(
          'ns\' = None /\\ Go(p, "act.back")',
          'ns\' = None /\\ Go(p, "act.relink")',
        ),
  },
  {
    document: install,
    name: "Repair ignores the aside directory and provisions a new store",
    expectedRules: ["DataKept"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ IF live = None /\\ copy = st.cur\n     THEN live' = copy /\\ copy' = None /\\ Touch\n",
        "  /\\ IF live = None\n     THEN live' = \"fresh\" /\\ copy' = copy /\\ Touch\n",
      ),
  },
  {
    document: install,
    name: "Repair trusts the symlink a dead activate left",
    expectedRules: ["RepairSettles"],
    mutate: (spec) =>
      spec.replace("Relink == link' = st.cur", "Relink == UNCHANGED link"),
  },
  {
    document: install,
    name: "Repair leaves a running gateway drained",
    expectedRules: ["RepairSettles"],
    mutate: (spec) =>
      spec.replace(
        "     ELSE svc' = [svc EXCEPT !.drained = FALSE] /\\ UNCHANGED live\n",
        "     ELSE UNCHANGED <<svc, live>>\n",
      ),
  },
  {
    document: install,
    name: "Status reopens a drained gateway as it reads",
    expectedRules: ["StatusReadOnly"],
    mutate: (spec) =>
      spec.replace(
        "Status ==\n  /\\ UNCHANGED host\n",
        'Status ==\n  /\\ pc["a"] = "act.copy"\n  /\\ svc\' = [svc EXCEPT !.drained = FALSE]\n  /\\ UNCHANGED <<dir, link, st, Store, desk>>\n',
      ),
  },
  {
    document: install,
    name: "Rename the cold copy into place before its contents are flushed",
    expectedRules: ["DataKept"],
    mutate: (spec) =>
      spec.replace(
        "Loose(p) == loose\n",
        'Loose(p) == IF pc[p] = "act.copy" /\\ copy\' # copy /\\ arg[p] = "v3" THEN loose \\cup {"copy"} ELSE loose\n',
      ),
  },
  {
    document: install,
    name: "Rename a staged version into place before its contents are flushed",
    expectedRules: ["PendingKept"],
    mutate: (spec) =>
      spec.replace(
        "Loose(p) == loose\n",
        'Loose(p) == IF pc[p] = "stage.rename" THEN loose \\cup {arg[p]} ELSE loose\n',
      ),
  },
  {
    document: install,
    name: "Reserve the version in pending before it is renamed into place",
    expectedRules: ["PendingKept"],
    mutate: (spec) =>
      spec
        .replace(
          '  /\\ IF dir[arg[p]] = "staged" THEN Go(p, "stage.reserve") /\\ UNCHANGED dir\n' +
            '     ELSE dir\' = [dir EXCEPT ![arg[p]] = "partial"] /\\ Go(p, "stage.rename")\n' +
            "  /\\ UNCHANGED <<link, st, svc, Store, desk, ns, lock, from, clash>>",
          '  /\\ IF dir[arg[p]] = "staged" THEN Go(p, "stage.reserve") /\\ UNCHANGED <<dir, st>>\n' +
            '     ELSE dir\' = [dir EXCEPT ![arg[p]] = "partial"] /\\ Go(p, "stage.rename")\n' +
            "          /\\ st' = [st EXCEPT !.pend = arg[p]]\n" +
            "  /\\ UNCHANGED <<link, svc, Store, desk, ns, lock, from, clash>>",
        )
        .replace(
          '  /\\ dir\' = [dir EXCEPT ![arg[p]] = "staged"] /\\ Go(p, "stage.reserve")\n' +
            "  /\\ UNCHANGED <<link, st, svc, Store, desk, ns, lock, from, clash>>",
          '  /\\ dir\' = [dir EXCEPT ![arg[p]] = "staged"] /\\ Done(p)\n' +
            "  /\\ UNCHANGED <<link, st, svc, Store, desk, ns, clash>>",
        ),
  },
  {
    document: operation,
    name: "Probe goes on while an earlier call still holds the flock",
    expectedRules: ["CallsNeverCollide"],
    mutate: (spec) =>
      spec.replace(
        '     ELSE LET after == CASE hbusy # None -> "Waiting"\n                         [] hrun # hcur ->',
        "     ELSE LET after == CASE hrun # hcur ->",
      ),
  },
  {
    document: operation,
    name: "Keep the old gateway's confirmation when a probe pins the reinstalled host",
    expectedRules: ["CredentialOfIdentity"],
    mutate: (spec) =>
      spec.replace("conf' = IF pin = hgid THEN conf ELSE NoConf", "conf' = conf"),
  },
  {
    document: operation,
    name: "Keep the old build's confirmation after a rebuild under the flock",
    expectedRules: ["DoneAfterCommit"],
    mutate: (spec) =>
      spec.replace(
        "conf' = IF conf.build = hbuild THEN conf ELSE NoConf",
        "conf' = conf",
      ),
  },
  {
    document: operation,
    name: "Accept a ready reply of any version",
    expectedRules: ["RegisterAfterHealth", "DoneAfterCommit"],
    mutate: (spec) =>
      spec.replace(
        '             [] hrun # Target -> Refuse("health_mismatch") /\\ UNCHANGED conf\n',
        "",
      ),
  },
  {
    document: operation,
    name: "Mint on the status check alone, without naming the pinned gateway",
    expectedRules: ["MintOnPinned"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ IF hgid = pin\n     THEN /\\ Effect("mint")',
        '  /\\ IF TRUE\n     THEN /\\ Effect("mint")',
      ),
  },
  {
    document: operation,
    name: "Check the gateway id neither at the mint nor in the ready reply",
    expectedRules: ["MintOnPinned", "CredentialOfIdentity"],
    mutate: (spec) =>
      spec
        .replace(
          '  /\\ IF hgid = pin\n     THEN /\\ Effect("mint")',
          '  /\\ IF TRUE\n     THEN /\\ Effect("mint")',
        )
        .replace(
          '             [] hgid # pin -> Refuse("wrong_gateway") /\\ UNCHANGED conf\n',
          "",
        ),
  },
  {
    document: operation,
    name: "Forward the ready check to a port on the host's shared loopback",
    expectedRules: ["CredentialStaysHome"],
    mutate: (spec) =>
      spec.replace('Peers == {"gateway"}', 'Peers == {"gateway", "other"}'),
  },
  {
    document: operation,
    name: "Mint a new credential on every run, update included",
    expectedRules: ["RegisteredCredentialLive"],
    mutate: (spec) =>
      spec
        .replace(
          '  /\\ phase = "Registering" /\\ cred = NoCred /\\ reg = NoReg /\\ hbusy = None\n',
          '  /\\ phase = "Registering" /\\ cred = NoCred /\\ hbusy = None\n',
        )
        .replace(
          '       /\\ c = "mint" => cred = NoCred /\\ reg = NoReg\n',
          '       /\\ c = "mint" => cred = NoCred\n',
        ),
  },
  {
    document: operation,
    name: "Mint without revoking the key's earlier credential",
    expectedRules: ["OneLiveCredential"],
    mutate: (spec) =>
      spec.replace(
        "hcreds' = {Cred(hgid, mints + 1)}",
        "hcreds' = hcreds \\cup {Cred(hgid, mints + 1)}",
      ),
  },
  {
    document: operation,
    name: "Resume a re-run at the status check after a dropped activate",
    expectedRules: ["DoneAfterCommit"],
    mutate: (spec) =>
      spec
        .replace(
          "  /\\ run' = run + 1 /\\ phase' = \"Probing\" /\\ cause' = None",
          '  /\\ run\' = run + 1 /\\ phase\' = (IF hpend THEN "StatusChecking" ELSE "Probing") /\\ cause\' = None',
        )
        .replace("regs' = 0 /\\ pin' = None", "regs' = 0 /\\ pin' = pin"),
  },
  {
    document: operation,
    name: "Mint for a name not yet added without reading the laptop's other registrations",
    expectedRules: ["OtherRegistrationLive"],
    mutate: (spec) => spec.replace("  /\\ IF oreg.gid = pin\n", "  /\\ IF FALSE\n"),
  },
  {
    document: operation,
    name: "Read the registrations without holding the gateway's lock to the end of the run",
    expectedRules: ["OtherRegistrationLive"],
    mutate: (spec) =>
      spec.replace("  /\\ ~(claimed = hgid /\\ phase \\notin Ended)\n", ""),
  },
  {
    document: operation,
    name: "Update a registered host without checking the probe's gateway id",
    expectedRules: ["ChangesOnlyRegistered"],
    mutate: (spec) =>
      spec.replace("  /\\ IF reg # NoReg /\\ hgid # reg.gid\n", "  /\\ IF FALSE\n"),
  },
  {
    document: operation,
    name: "Plan wording: Done means the host is current now",
    expectedRules: ["DoneAfterCommit"],
    mutate: (spec) =>
      spec.replace(
        'DoneAfterCommit == phase = "Done" => seenCommit /\\ conf # NoConf /\\ conf.ver = Target',
        'DoneAfterCommit == phase = "Done" => hcur = Target',
      ),
  },
]
