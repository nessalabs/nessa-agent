const install = "host-remote-host-install"
const operation = "host-remote-remote-operation"

export const probes = [
  {
    document: install,
    // Bounded to fit the state limit: the other machine's call is let in
    // only as a prune while this machine's activate waits for health.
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
    // Bounded to fit the state limit: only an activate gets past.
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
    name: "Start the desktop gateway without the namespace flock",
    expectedRules: ["OneWriter"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ desk = "stopped" /\\ svc.ver = None\n',
        '  /\\ desk = "stopped"\n',
      ),
  },
  {
    document: install,
    name: "Refuse insufficient_space and leave the gateway drained",
    expectedRules: ["DrainOwned"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ \\/ Run(link) /\\ Done(p) /\\ UNCHANGED <<copy, aside>>\n",
        "  /\\ \\/ UNCHANGED <<svc, live>> /\\ Done(p) /\\ UNCHANGED <<copy, aside>>\n",
      ),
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
          '/\\ live\' = None /\\ Go(p, "act.relink")',
          '/\\ live\' = None /\\ Go(p, "act.copyin")',
        )
        .replace(
          '  /\\ link\' = from[p].cur /\\ Go(p, "act.copyin")',
          '  /\\ link\' = from[p].cur /\\ Go(p, "act.back")',
        )
        .replace(
          "  /\\ live' = copy /\\ copy' = None /\\ Go(p, \"act.back\")",
          "  /\\ live' = copy /\\ copy' = None /\\ Go(p, \"act.relink\")",
        ),
  },
  {
    document: install,
    name: "Repair ignores the aside directory and provisions a new store",
    expectedRules: ["DataKept"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ IF live = None /\\ copy = st.cur\n     THEN live' = copy /\\ copy' = None\n",
        "  /\\ IF live = None\n     THEN live' = \"fresh\" /\\ copy' = copy\n",
      ),
  },
  {
    document: install,
    name: "Repair trusts the symlink a dead activate left",
    expectedRules: ["RepairSettles"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ link\' = st.cur /\\ Go(p, "repair.copyin")',
        '  /\\ UNCHANGED link /\\ Go(p, "repair.copyin")',
      ),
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
    // Bounded to fit the state limit: status reopens only while an
    // update holds its drain, which is the harm (it takes the drain away).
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
    name: "Reserve the version in pending before it is renamed into place",
    expectedRules: ["PendingKept"],
    mutate: (spec) =>
      spec
        .replace(
          '  /\\ IF dir[arg[p]] = "staged" THEN Go(p, "stage.reserve") /\\ UNCHANGED dir\n' +
            '     ELSE dir\' = [dir EXCEPT ![arg[p]] = "partial"] /\\ Go(p, "stage.rename")\n' +
            "  /\\ UNCHANGED <<link, st, svc, Store, desk, lock, from>>",
          '  /\\ IF dir[arg[p]] = "staged" THEN Go(p, "stage.reserve") /\\ UNCHANGED <<dir, st>>\n' +
            '     ELSE dir\' = [dir EXCEPT ![arg[p]] = "partial"] /\\ Go(p, "stage.rename")\n' +
            "          /\\ st' = [st EXCEPT !.pend = arg[p]]\n" +
            "  /\\ UNCHANGED <<link, svc, Store, desk, lock, from>>",
        )
        .replace(
          '  /\\ dir\' = [dir EXCEPT ![arg[p]] = "staged"] /\\ Go(p, "stage.reserve")\n' +
            "  /\\ UNCHANGED <<link, st, svc, Store, desk, lock, from>>",
          '  /\\ dir\' = [dir EXCEPT ![arg[p]] = "staged"] /\\ Done(p)\n' +
            "  /\\ UNCHANGED <<link, st, svc, Store, desk>>",
        ),
  },
  {
    document: operation,
    name: "Probe goes on while an earlier call still holds the flock",
    expectedRules: ["CallsNeverCollide"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ CASE hbusy # None -> phase\' = "Waiting" /\\ UNCHANGED seenCommit\n       [] hrun # hcur ->',
        "  /\\ CASE hrun # hcur ->",
      ),
  },
  {
    document: operation,
    name: "Accept a healthy gateway of any version",
    expectedRules: ["RegisterAfterHealth", "DoneAfterCommit"],
    mutate: (spec) =>
      spec.replace(
        '       [] OTHER -> Refuse("health_mismatch") /\\ UNCHANGED conf\n',
        "       [] OTHER -> conf' = [ver |-> hrun, gid |-> hgid] /\\ phase' = \"Registering\" /\\ UNCHANGED cause\n",
      ),
  },
  {
    document: operation,
    name: "Health over a connection that does not verify the pinned key",
    expectedRules: ["CredentialOfIdentity"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ CASE hgid # pin -> Refuse("identity_changed") /\\ UNCHANGED conf\n       [] hrun = Target ->',
        "  /\\ CASE hrun = Target ->",
      ),
  },
  {
    document: operation,
    name: "Register a credential without checking which gateway minted it",
    expectedRules: ["CredentialOfIdentity"],
    mutate: (spec) => spec.replace("     IN IF c.gid = conf.gid\n", "     IN IF TRUE\n"),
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
        )
        .replace(
          '  /\\ phase = "Registering" /\\ (cred # NoCred \\/ reg # NoReg)',
          '  /\\ phase = "Registering" /\\ cred # NoCred',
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
    name: "Resume a re-run at the health check after a dropped activate",
    expectedRules: ["DoneAfterCommit"],
    mutate: (spec) =>
      spec
        .replace(
          "  /\\ run' = run + 1 /\\ phase' = \"Probing\" /\\ cause' = None",
          '  /\\ run\' = run + 1 /\\ phase\' = (IF hpend THEN "HealthChecking" ELSE "Probing") /\\ cause\' = None',
        )
        .replace("regs' = 0 /\\ pin' = None", "regs' = 0 /\\ pin' = pin"),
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
