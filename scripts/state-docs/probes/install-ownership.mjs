export const probes = [
  [
    "Hide recovery while a Move lacks confirmation",
    "UnansweredCanRecover",
    '(Waiting \\/ transport = "Disconnected" \\/',
    '(transport = "Disconnected" \\/',
  ],
  [
    "Let observer loss hide a native terminal result",
    "TerminalRemainsVisible",
    "IF Authoritative THEN view.state ELSE transport",
    'IF Authoritative /\\ ~(view.state = "Installed" /\\ transport = "Disconnected") THEN view.state ELSE transport',
  ],
  [
    "Let a hung Check hide a confirmed Failed result",
    "FailureRetainsExit",
    "IF Authoritative THEN view.state ELSE transport",
    'IF Authoritative /\\ ~(ConfirmedFailure /\\ requested # -1 /\\ transport = "Checking") THEN view.state ELSE transport',
  ],
  [
    "Let a held observation hide Check during a known copy",
    "AdmittedWorkCanRecheck",
    'view.state = "Copying" \\/ (ConfirmedFailure',
    '(view.state = "Copying" /\\ transport # "Connected") \\/ (ConfirmedFailure',
  ],
  [
    "Accept the revision from before a conclusive failure",
    "AdmissionAlwaysFresh",
    "Actionable(host) /\\ WireRevision = host.revision",
    "Actionable(host) /\\ WireRevision <= host.revision",
  ],
  [
    "Let controlled Cancel close after copy admission",
    "CancelCannotInterrupt",
    'MayCancel /\\ host.state \\notin {"Copying", "Closing"}',
    'MayCancel /\\ (host.state \\notin {"Copying", "Closing"} \\/ worker = "Admitted")',
  ],
  [
    "Let an outstanding Move reserve after controlled Cancel wins",
    "CancelFencesDelivery",
    "IF Actionable(host) /\\ WireRevision = host.revision",
    'IF (Actionable(host) /\\ WireRevision = host.revision) \\/ (host = Snapshot("Closing", 1) /\\ wire = "Queued")',
  ],
  [
    "Check status replays the unanswered Move",
    "CheckNeverDispatches",
    "    /\\ UNCHANGED <<host, view, requested, wire, worker>>\n\nIntentAcknowledged",
    '    /\\ wire\' = "Queued"\n    /\\ UNCHANGED <<host, view, requested, worker>>\n\nIntentAcknowledged',
  ],
  [
    "An observer overwrites a newer native snapshot",
    "ProjectionNeverRegresses",
    "IF snapshot.revision > view.revision THEN snapshot ELSE view",
    "snapshot",
  ],
  [
    "Call the copier before the intent record is acknowledged",
    "CopyFollowsIntent",
    '    /\\ worker = "Intent"\n    /\\ worker\' = "Copied"',
    '    /\\ worker \\in {"Intent", "Admitted"}\n    /\\ worker\' = "Copied"',
  ],
  [
    "Claim Installed without an acknowledged outcome receipt",
    "InstalledRequiresAcknowledgement",
    '    /\\ worker\' = "Unacknowledged"\n    /\\ host\' = Advance("Uncertain")',
    '    /\\ worker\' = "Unacknowledged"\n    /\\ host\' = Advance("Installed")',
  ],
].map(([name, rule, before, after]) => ({
  document: "proposed-install-ownership",
  name,
  expectedRules: [rule],
  mutate: (spec) => spec.replace(before, after),
}))
