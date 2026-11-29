const install = "host-startup-move-to-applications"
const renderer = "host-startup-observe-the-app-install"

export const probes = [
  ...[
    [
      "Admit a delayed Move from a stale revision",
      "AdmissionIsRevisionBound",
      "/\\ expected = gate.revision",
      "/\\ expected <= gate.revision",
    ],
    [
      "Accept a Move from outside the main install surface",
      "AdmissionIsRevisionBound",
      '    /\\ origin = "MainInstall"\n',
      '    /\\ (origin = "MainInstall" \\/ (origin = "OtherWindow" /\\ count = 0 /\\ gate.epoch = 0 /\\ destination = "Foreign"))\n',
    ],
    [
      "Close the host while an admitted worker is queued",
      "CloseDoesNotAbandonWorker",
      "    /\\ ~Copying\n",
      "",
    ],
    [
      "Start copying with an unacknowledged intent",
      "IntentPrecedesCopy",
      '    /\\ Current.intent = "Acknowledged"\n',
      '    /\\ (Current.intent = "Acknowledged" \\/ (Current.intent = "RenamedUnacknowledged" /\\ count = 1 /\\ gate.epoch = 0 /\\ destination = "Vacant"))\n',
    ],
    [
      "Publish into a name occupied after staging starts",
      "NoReplacement",
      'PublishExclusively ==\n    /\\ At("Staged")\n    /\\ destination = "Vacant"',
      'PublishExclusively ==\n    /\\ At("Staged")',
    ],
    [
      "Report an ambiguous rename that replaced an already occupied name",
      "NoReplacement",
      'PublishAmbiguously ==\n    /\\ At("Staged")\n    /\\ destination = "Vacant"',
      'PublishAmbiguously ==\n    /\\ At("Staged")',
    ],
    [
      "Write the outcome receipt while staging cleanup is still pending",
      "CleanupPrecedesOutcomeAudit",
      'RecordOutcome ==\n    /\\ At("AfterCleanup")',
      'RecordOutcome ==\n    /\\ gate.phase \\in {"AfterCleanup", "Cleanup"}',
    ],
    [
      "Settle before trying to write the outcome receipt",
      "OutcomeAuditPrecedesSettlement",
      'SettleAfterAudit ==\n    /\\ At("AfterAudit")',
      'SettleAfterAudit ==\n    /\\ gate.phase \\in {"AfterCleanup", "AfterAudit"}',
    ],
    [
      "Treat an unacknowledged outcome as a successful install",
      "SettlementDescribesEvidence",
      'IF report.audit # "Acknowledged" \\/ report.cleanup \\notin Clean THEN "Uncertain"',
      'IF (report.audit # "Acknowledged" /\\ report.copy # "Published") \\/ report.cleanup \\notin Clean THEN "Uncertain"',
    ],
    [
      "Replay the previous queued attempt when the app reopens",
      "NoReplayAcrossProcesses",
      "gate' = Idle(gate.epoch + 1)",
      'gate\' = [Idle(gate.epoch + 1) EXCEPT !.attempt = gate.attempt, !.phase = "Queued"]',
    ],
  ].map(([name, rule, before, after]) => ({
    document: install,
    name,
    expectedRules: [rule],
    mutate: (spec) => spec.replace(before, after),
  })),
  {
    document: renderer,
    name: "Let a delayed observer reply overwrite newer native evidence",
    expectedRules: ["DisplayedEvidenceNeverRegresses"],
    mutate: (spec) =>
      spec.replace("IF next.revision > current.revision THEN next ELSE current", "next"),
  },
  {
    document: renderer,
    name: "Enable Cancel while the prompt displays a pending copy",
    expectedRules: ["PendingCopyDisablesQuit"],
    mutate: (spec) =>
      spec.replace(
        'Status \\notin {"Checking", "Copying", "Closing"}',
        'Status \\notin {"Checking", "Closing"}',
      ),
  },
  ...[
    [
      "Known gap: checking current Idle can strand a Move with no reply",
      "RecoveryAvailableWhileAdmissionUnknown",
    ],
    [
      "Known gap: losing the old observer can hide an authoritative Done",
      "InstalledSurvivesObservationLoss",
    ],
  ].map(([name, rule]) => ({
    document: renderer,
    name,
    expectedRules: [rule],
    additionalRule: rule,
  })),
]
