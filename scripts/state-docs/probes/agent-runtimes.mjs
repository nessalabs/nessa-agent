const resolutionInit = '/\\ ver["P"] = 2 /\\ ver["B"] /= 1'

const launchInit =
  '/\\ ver \\in [Files -> Versions] /\\ ver["A"] /= 0 /\\ ver["Y"] = 2 /\\ ver["B"] = 0'

const updateScope =
  "ControlScope == crashes + auditFails <= 1 /\\ (crashes = 0 \\/ pathSets = 0)"

const quietUpdate = "ControlScope == crashes + auditFails = 0"

const crashUpdate = "ControlScope == crashes <= 1 /\\ auditFails = 0 /\\ pathSets = 0"

const safetyOnly = (spec) =>
  spec.replace(/^(\w*Converges) == <>\[\].*$/gm, "$1 == []TypeOK")

const checked = (probe) => ({
  ...probe,
  mutate: (spec) => {
    const changed = probe.mutate(spec)
    return changed === spec ? spec : safetyOnly(changed)
  },
})

const swap = (spec, edits) =>
  edits.reduce((text, [from, to]) => text.split(from).join(to), spec)

const controls = [
  {
    document: "gateway-host-agent-runtimes",
    name: "R-single-flight",
    expectedRules: ["SingleFlight"],
    mutate: (spec) => swap(spec, [["KillOnRecheck == TRUE", "KillOnRecheck == FALSE"]]),
  },
  {
    document: "gateway-host-agent-runtimes",
    name: "R-capture-outlives-gateway",
    expectedRules: ["NoCaptureOutlivesGateway"],
    mutate: (spec) =>
      swap(spec, [["CapturesDieWithGateway == TRUE", "CapturesDieWithGateway == FALSE"]]),
  },
  {
    document: "gateway-host-agent-runtimes",
    name: "R-stale-probe-kept",
    expectedRules: ["KnownTruthful"],
    mutate: (spec) => swap(spec, [["DropStale == TRUE", "DropStale == FALSE"]]),
  },
  {
    document: "gateway-host-agent-runtimes",
    name: "R-fallback-before-login-path",
    expectedRules: ["OrderFollowsContract"],
    mutate: (spec) =>
      swap(spec, [
        ['Preference == <<"P", "A", "B">>', 'Preference == <<"P", "B", "A">>'],
      ]),
  },
  {
    document: "gateway-host-agent-runtimes",
    name: "R-pin-not-first",
    expectedRules: ["OrderFollowsContract"],
    mutate: (spec) =>
      swap(spec, [
        ['Preference == <<"P", "A", "B">>', 'Preference == <<"A", "P", "B">>'],
      ]),
  },
  {
    document: "gateway-host-agent-runtimes",
    name: "R-ready-below-minimum-at-startup",
    expectedRules: ["ReadyInBand"],
    mutate: (spec) =>
      swap(spec, [
        [
          'IF Unsettled THEN (IF Active /= "none" /\\ Ok(Active) THEN "Ready" ELSE "Resolving")',
          'IF Unsettled THEN (IF Active /= "none" THEN "Ready" ELSE "Resolving")',
        ],
      ]),
  },
  {
    document: "gateway-host-agent-runtimes",
    name: "R-launch-whenever-ready",
    expectedRules: ["LaunchHasCapturedEnv", "ProvisionalNeverAdmits"],
    mutate: (spec) =>
      swap(spec, [
        ['Status = "Ready" /\\ ~Provisional /\\ envCur\n', 'Status = "Ready"\n'],
        [resolutionInit, `${resolutionInit} /\\ ver["A"] = 2`],
      ]),
  },
  {
    document: "gateway-host-agent-runtimes",
    name: "R-provisional-ready-admits",
    expectedRules: ["ProvisionalNeverAdmits"],
    mutate: (spec) =>
      swap(spec, [
        [
          'Status = "Ready" /\\ ~Provisional /\\ envCur\n',
          'Status = "Ready" /\\ envCur\n',
        ],
      ]),
  },
  {
    document: "gateway-host-agent-runtimes",
    name: "R-readiness-before-capture",
    expectedRules: ["LaunchHasCapturedEnv"],
    mutate: (spec) =>
      swap(spec, [['Active /= "none" /\\ envCur\n', 'Active /= "none"\n']]),
  },
  {
    document: "gateway-host-agent-runtimes",
    name: "R-missing-while-capturing",
    expectedRules: ["NoMissingWhileCapturing"],
    mutate: (spec) =>
      swap(spec, [
        [
          'IF Unsettled THEN (IF Active /= "none" /\\ Ok(Active) THEN "Ready" ELSE "Resolving")',
          'IF Unsettled THEN (IF Active /= "none" /\\ Ok(Active) THEN "Ready" ELSE IF Active = "none" THEN "Missing" ELSE "Resolving")',
        ],
      ]),
  },
  {
    document: "gateway-host-agent-runtimes",
    name: "R-shadowed-without-newer",
    expectedRules: ["ShadowedOnlyWithNewer"],
    mutate: (spec) =>
      swap(spec, [
        [
          'ELSE IF \\E c \\in VisibleSet \\ {Active} : Ok(c) /\\ known[c] > known[Active] THEN "Shadowed"',
          'ELSE IF TRUE THEN "Shadowed"',
        ],
      ]),
  },
  {
    document: "gateway-host-agent-runtimes",
    name: "R-recheck-keeps-old-capture",
    expectedRules: ["CaptureTruthful"],
    mutate: (spec) =>
      swap(spec, [
        [
          "  /\\ capture' = \"inflight\" /\\ seenA' = FALSE /\\ envCur' = FALSE\n  /\\ known' = [c \\in Cand |-> U] /\\ Bump\n  /\\ fdirty' = FALSE /\\ pdirty' = FALSE",
          "  /\\ UNCHANGED <<capture, seenA, envCur>>\n  /\\ known' = [c \\in Cand |-> U] /\\ Bump\n  /\\ fdirty' = FALSE /\\ pdirty' = FALSE",
        ],
      ]),
  },
  {
    document: "gateway-host-agent-runtimes",
    name: "R-recheck-keeps-known",
    expectedRules: ["KnownTruthful"],
    mutate: (spec) =>
      swap(spec, [
        [
          "  /\\ known' = [c \\in Cand |-> U] /\\ Bump\n  /\\ fdirty' = FALSE /\\ pdirty' = FALSE",
          "  /\\ UNCHANGED known /\\ Bump\n  /\\ fdirty' = FALSE /\\ pdirty' = FALSE",
        ],
      ]),
  },
  {
    document: "gateway-host-agent-runtime-launch",
    name: "L-spawn-skips-identity",
    expectedRules: ["LaunchVerified"],
    mutate: (spec) =>
      swap(spec, [
        ["CheckIdentityAtSpawn == TRUE", "CheckIdentityAtSpawn == FALSE"],
        [launchInit, `${launchInit} /\\ ver["A"] = 2`],
      ]),
  },
  {
    document: "gateway-host-agent-runtime-launch",
    name: "L-session-skips-identity",
    expectedRules: ["CliIsVerified"],
    mutate: (spec) =>
      swap(spec, [
        ["CheckIdentityAtSession == TRUE", "CheckIdentityAtSession == FALSE"],
        [launchInit, `${launchInit} /\\ ver["A"] = 2`],
      ]),
  },
  {
    document: "gateway-host-agent-runtime-launch",
    name: "L-spawn-checks-startup-snapshot",
    expectedRules: ["LaunchVerified"],
    mutate: (spec) =>
      swap(spec, [
        [
          "(CheckSnapshotAtSpawn => Satisfies(verified.v, snap))",
          "(CheckSnapshotAtSpawn => Satisfies(verified.v, 1))",
        ],
        [launchInit, `${launchInit} /\\ ver["A"] = 3`],
      ]),
  },
  {
    document: "gateway-host-agent-runtime-launch",
    name: "L-spawn-skips-env",
    expectedRules: ["LaunchHasCapturedEnv"],
    mutate: (spec) =>
      swap(spec, [
        ["CheckEnvAtSpawn == TRUE", "CheckEnvAtSpawn == FALSE"],
        [launchInit, `${launchInit} /\\ ver["A"] = 2`],
      ]),
  },
  {
    document: "gateway-host-agent-runtime-launch",
    name: "L-spawn-skips-link",
    expectedRules: ["LaunchVerified"],
    mutate: (spec) =>
      swap(spec, [
        ["CheckLinkAtSpawn == TRUE", "CheckLinkAtSpawn == FALSE"],
        [launchInit, `${launchInit} /\\ ver["A"] = 2`],
      ]),
  },
  {
    document: "gateway-host-agent-runtime-launch",
    name: "L-session-skips-link",
    expectedRules: ["CliIsVerified"],
    mutate: (spec) =>
      swap(spec, [
        ["CheckLinkAtSession == TRUE", "CheckLinkAtSession == FALSE"],
        [launchInit, `${launchInit} /\\ ver["A"] = 2`],
      ]),
  },
  {
    document: "gateway-host-agent-runtime-launch",
    name: "L-spawn-by-resolved-file",
    expectedRules: ["LaunchRunsPinnedFile"],
    mutate: (spec) =>
      swap(spec, [
        ["SpawnByName == TRUE", "SpawnByName == FALSE"],
        [launchInit, `${launchInit} /\\ ver["A"] = 2`],
      ]),
  },
  {
    document: "gateway-host-agent-runtime-launch",
    name: "L-session-skips-snapshot",
    expectedRules: ["CliSatisfiesSnapshotAtExec"],
    mutate: (spec) =>
      swap(spec, [
        ["CheckSnapshotAtSession == TRUE", "CheckSnapshotAtSession == FALSE"],
        [launchInit, `${launchInit} /\\ ver["A"] = 3`],
      ]),
  },
  {
    document: "gateway-host-agent-runtime-launch",
    name: "L-pin-keeps-old-entry",
    expectedRules: ["LaunchRunsPinnedFile"],
    mutate: (spec) =>
      swap(spec, [
        ["CheckPin == TRUE", "CheckPin == FALSE"],
        [launchInit, `${launchInit} /\\ ver["A"] = 2`],
      ]),
  },
  {
    document: "gateway-host-agent-runtime-launch",
    name: "L-probe-skips-file-check",
    expectedRules: ["VerifiedIsCurrent"],
    mutate: (spec) =>
      swap(spec, [
        ["CheckFileAfterAnswer == TRUE", "CheckFileAfterAnswer == FALSE"],
        [launchInit, `${launchInit} /\\ ver["A"] = 2`],
      ]),
  },
  {
    document: "gateway-agent-runtime-start",
    name: "X-admit-before-lease",
    expectedRules: ["SpawnSatisfiesSnapshot", "BlockNeverBypassed", "SpawnHasCurrentEnv"],
    mutate: (spec) => swap(spec, [["AdmitAtSpawn == TRUE", "AdmitAtSpawn == FALSE"]]),
  },
  {
    document: "gateway-agent-runtime-start",
    name: "X-lease-waits-under-guard",
    expectedRules: ["GuardNeverWaits"],
    mutate: (spec) =>
      swap(spec, [["LeaseNeverWaits == TRUE", "LeaseNeverWaits == FALSE"]]),
  },
  {
    document: "gateway-agent-runtime-start",
    name: "X-admit-ignores-blocked-list",
    expectedRules: ["BlockNeverBypassed"],
    mutate: (spec) =>
      swap(spec, [["AdmitChecksBlocked == TRUE", "AdmitChecksBlocked == FALSE"]]),
  },
  {
    document: "gateway-agent-runtime-start",
    name: "X-spawn-before-capture",
    expectedRules: ["SpawnHasCurrentEnv"],
    mutate: (spec) =>
      swap(spec, [["AdmitWaitsForEnv == TRUE", "AdmitWaitsForEnv == FALSE"]]),
  },
  {
    document: "gateway-agent-runtime-start",
    name: "X-publish-keeps-generation",
    expectedRules: ["StatusCurrent"],
    mutate: (spec) => swap(spec, [["PublishBumps == TRUE", "PublishBumps == FALSE"]]),
  },
  {
    document: "gateway-agent-runtime-start",
    name: "X-pin-keeps-generation",
    expectedRules: ["StatusCurrent"],
    mutate: (spec) => swap(spec, [["PinBumps == TRUE", "PinBumps == FALSE"]]),
  },
  {
    document: "gateway-agent-runtime-start",
    name: "X-stale-probe-published",
    expectedRules: ["StatusCurrent"],
    mutate: (spec) => swap(spec, [["  /\\ IF ~probe.stale\n", "  /\\ IF TRUE\n"]]),
  },
  {
    document: "gateway-agent-runtime-status",
    name: "Publish a probe result after a newer generation began",
    expectedRules: ["StatusCurrent"],
    mutate: (spec) => swap(spec, [["\nGenCheck == TRUE", "\nGenCheck == FALSE"]]),
  },
  {
    document: "gateway-agent-runtime-status",
    name: "Store a path without starting a generation",
    expectedRules: ["StatusCurrent"],
    mutate: (spec) => swap(spec, [["\nInvalidates == TRUE", "\nInvalidates == FALSE"]]),
  },
  {
    document: "gateway-agent-runtime-status",
    name: "Change the found program on a capture without a generation",
    expectedRules: ["StatusCurrent"],
    mutate: (spec) => swap(spec, [["\nCaptureBumps == TRUE", "\nCaptureBumps == FALSE"]]),
  },
  {
    document: "gateway-agent-runtime-status",
    name: "Publish a snapshot without a generation",
    expectedRules: ["StatusCurrent"],
    mutate: (spec) => swap(spec, [["\nPublishBumps == TRUE", "\nPublishBumps == FALSE"]]),
  },
  {
    document: "gateway-agent-runtime-status",
    name: "Answer Re-check from the cached status",
    expectedRules: ["StatusCurrent"],
    mutate: (spec) => swap(spec, [["\nRecheckBumps == TRUE", "\nRecheckBumps == FALSE"]]),
  },
  {
    document: "gateway-agent-runtime-status",
    name: "Keep the window's generation high-water mark across a gateway restart",
    expectedRules: ["ClientCurrent"],
    mutate: (spec) => swap(spec, [["\nEpochReset == TRUE", "\nEpochReset == FALSE"]]),
  },
  {
    document: "gateway-runtime-pin-command",
    name: "Start a generation only when the pin command answers success",
    expectedRules: ["PinSeen"],
    mutate: (spec) => swap(spec, [["\nBumpOnError == TRUE", "\nBumpOnError == FALSE"]]),
  },
  {
    document: "gateway-runtime-pin-command",
    name: "Hand the probe the command's own path instead of the stored pin",
    expectedRules: ["PinSeen"],
    mutate: (spec) =>
      swap(spec, [["\nProbeReadsStore == TRUE", "\nProbeReadsStore == FALSE"]]),
  },
  {
    document: "gateway-runtime-pin-command",
    name: "Store a path before validating it",
    expectedRules: ["NothingInvalidStored"],
    mutate: (spec) =>
      swap(spec, [["\nValidateFirst == TRUE", "\nValidateFirst == FALSE"]]),
  },
  {
    document: "gateway-runtime-pin-command",
    name: "Publish a probe answer though a newer pin started a generation",
    expectedRules: ["PinSeen"],
    mutate: (spec) => swap(spec, [["\nGenCheck == TRUE", "\nGenCheck == FALSE"]]),
  },
  {
    document: "gateway-agent-runtime-update",
    name: "Open a chat while the agent's update runs",
    expectedRules: ["NoOpenWhileUpdating"],
    mutate: (spec) =>
      swap(spec, [
        ["\nFence == TRUE", "\nFence == FALSE"],
        [updateScope, quietUpdate],
      ]),
  },
  {
    document: "gateway-agent-runtime-update",
    name: "Serve before ending an updater an older run left running",
    expectedRules: ["NoOpenWhileUpdating"],
    mutate: (spec) => swap(spec, [["\nStartSweep == TRUE", "\nStartSweep == FALSE"]]),
  },
  {
    document: "gateway-agent-runtime-update",
    name: "Run a request again when its record says started and no worker owns it",
    expectedRules: ["OneUpdaterPerRequest", "InUseLeavesStateUnchanged"],
    mutate: (spec) =>
      swap(spec, [
        ["\nDedupJournal == TRUE", "\nDedupJournal == FALSE"],
        [updateScope, crashUpdate],
      ]),
  },
  {
    document: "gateway-agent-runtime-update",
    name: "Answer a duplicate from what is installed now",
    expectedRules: ["DuplicateGetsFirstOutcome"],
    mutate: (spec) =>
      swap(spec, [["\nAnswerFromJournal == TRUE", "\nAnswerFromJournal == FALSE"]]),
  },
  {
    document: "gateway-agent-runtime-update",
    name: "Lower the fence only after a successful updater",
    expectedRules: ["FenceNeverStuck"],
    mutate: (spec) => swap(spec, [["\nLowerAlways == TRUE", "\nLowerAlways == FALSE"]]),
  },
  {
    document: "gateway-agent-runtime-update",
    name: "Answer before the terminal record is written",
    expectedRules: ["AuditBeforeSuccess"],
    mutate: (spec) => swap(spec, [["\nAuditFirst == TRUE", "\nAuditFirst == FALSE"]]),
  },
  {
    document: "gateway-agent-runtime-update",
    name: "Record started before the drain can refuse",
    expectedRules: ["InUseLeavesStateUnchanged"],
    mutate: (spec) =>
      swap(spec, [["\nJournalAfterDrain == TRUE", "\nJournalAfterDrain == FALSE"]]),
  },
  {
    document: "gateway-agent-runtime-update",
    name: "Pin a path while an update runs",
    expectedRules: ["UpdatedWhatWasPinned"],
    mutate: (spec) => swap(spec, [["\nPathSlot == TRUE", "\nPathSlot == FALSE"]]),
  },
  {
    document: "gateway-agent-runtime-update",
    name: "Park a chat whose turn is still running",
    expectedRules: ["NoTurnEndedByUpdate"],
    mutate: (spec) =>
      swap(spec, [
        ["\nParkIdleOnly == TRUE", "\nParkIdleOnly == FALSE"],
        [updateScope, quietUpdate],
      ]),
  },
  {
    document: "gateway-catalog-activation",
    name: "A1 Fetch stores a bundle whose signature does not verify",
    expectedRules: ["CacheOnlyGood"],
    mutate: (spec) =>
      swap(spec, [['Accepts(o) ==\n  /\\ o.sig = "ok"\n', "Accepts(o) ==\n"]]),
  },
  {
    document: "gateway-catalog-activation",
    name: "A2 Fetch stores a bundle signed by a key this build does not trust",
    expectedRules: ["CacheTrustedWhenUp"],
    mutate: (spec) =>
      swap(spec, [
        [
          "  /\\ o.key \\in build.trusted\n  /\\ o.rev > Max(watermark[o.schema]",
          "  /\\ o.rev > Max(watermark[o.schema]",
        ],
      ]),
  },
  {
    document: "gateway-catalog-activation",
    name: "A3 Fetch compares with the baseline only, not the watermark",
    expectedRules: ["WatermarkNeverDecreases"],
    mutate: (spec) =>
      swap(spec, [
        ["o.rev > Max(watermark[o.schema], build.bundled)", "o.rev > build.bundled"],
      ]),
  },
  {
    document: "gateway-catalog-activation",
    name: "A4 Fetch takes any good bundle, no revision check",
    expectedRules: ["ActiveNeverDecreasesWhileUp"],
    mutate: (spec) =>
      swap(spec, [["o.rev > Max(watermark[o.schema], build.bundled)", "TRUE"]]),
  },
  {
    document: "gateway-catalog-activation",
    name: "A5 Start keeps a stored bundle the new build no longer trusts",
    expectedRules: ["CacheTrustedWhenUp"],
    mutate: (spec) =>
      swap(spec, [
        [
          "LET c == IF Trusted(build, cache[build.reads]) THEN cache[build.reads] ELSE None",
          "LET c == cache[build.reads]",
        ],
      ]),
  },
  {
    document: "gateway-catalog-activation",
    name: "A6 (reviewer R1) an unreadable state.json is reset to watermark 0 and remote resumes",
    expectedRules: ["WatermarkNeverDecreases"],
    mutate: (spec) =>
      swap(spec, [
        [
          "       ELSE /\\ remoteOff' = TRUE\n            /\\ active' = build.bundled\n            /\\ lastActive' = build.bundled\n            /\\ UNCHANGED <<cache, watermark, stateOk>>",
          "       ELSE /\\ remoteOff' = FALSE\n            /\\ active' = build.bundled\n            /\\ lastActive' = build.bundled\n            /\\ cache' = [s \\in Schemas |-> None]\n            /\\ watermark' = [s \\in Schemas |-> 0]\n            /\\ stateOk' = TRUE",
        ],
      ]),
  },
  {
    document: "gateway-catalog-activation",
    name: "A7 one watermark for every schema (round-1 design): a downgraded build is stuck",
    expectedRules: ["OwnSchemaNeverStuck"],
    mutate: (spec) =>
      swap(spec, [
        [
          "o.rev > Max(watermark[o.schema], build.bundled)",
          "o.rev > Max(Max(watermark[1], watermark[2]), build.bundled)",
        ],
      ]),
  },
  {
    document: "gateway-catalog-activation",
    name: "A8 a gateway that started on an unreadable state.json publishes the stored bundle anyway",
    expectedRules: ["UnreadableStateServesBaseline"],
    mutate: (spec) =>
      swap(spec, [
        [
          "Effective == IF remoteOff THEN build.bundled ELSE BestRev(build, cache[build.reads])",
          "Effective == BestRev(build, cache[build.reads])",
        ],
      ]),
  },
  {
    document: "gateway-catalog-snapshot",
    name: "S1 the override's minimum replaces the catalog's instead of raising it",
    expectedRules: ["OverrideOnlyTightens"],
    mutate: (spec) =>
      swap(spec, [
        ["min |-> Max(BaseMin, o.min)", "min |-> IF o.min > 0 THEN o.min ELSE BaseMin"],
      ]),
  },
  {
    document: "gateway-catalog-snapshot",
    name: "S2 (round-1 design) override.json may carry approval modes and the merge takes them",
    expectedRules: ["OverrideNeverGrantsModes"],
    mutate: (spec) =>
      swap(spec, [
        ["  /\\ o.modes = {}\n", ""],
        ["auto |-> CodeAuto,", "auto |-> CodeAuto \\cup o.modes,"],
      ]),
  },
  {
    document: "gateway-catalog-snapshot",
    name: "S3 an override model without a price row is accepted",
    expectedRules: ["PublishedModelsPriced"],
    mutate: (spec) => swap(spec, [["  /\\ o.add \\subseteq o.prices\n", ""]]),
  },
  {
    document: "gateway-catalog-snapshot",
    name: "S4 start with an invalid override drops the last accepted one",
    expectedRules: ["InvalidOverrideChangesNothing"],
    mutate: (spec) =>
      swap(spec, [
        [
          "LET o == IF Valid(file) THEN file ELSE accepted",
          "LET o == IF Valid(file) THEN file ELSE NoOverride",
        ],
      ]),
  },
  {
    document: "gateway-catalog-snapshot",
    name: "S5 (round-1 B2) admission keys staleness on CatalogRevision, not SnapshotId",
    expectedRules: ["AdmitMatchesCurrentRules"],
    mutate: (spec) =>
      swap(spec, [["  /\\ status.id = snap.id\n", "  /\\ status.rev = snap.rev\n"]]),
  },
  {
    document: "gateway-catalog-snapshot",
    name: "S6 an override publish keeps the snapshot id",
    expectedRules: ["SnapshotIdGrows"],
    mutate: (spec) =>
      swap(spec, [["Snap(accepted, snap.id + 1)", "Snap(accepted, snap.id)"]]),
  },
  {
    document: "gateway-catalog-turn-pricing",
    name: "T1 (reviewer R2) the egress prices a turn with the newest table it has",
    expectedRules: ["EgressCoversTurn"],
    mutate: (spec) =>
      swap(spec, [
        [
          "  /\\ Has(ts)\n  /\\ held' = ts\n",
          '  /\\ held\' = IF mode = "in-process" THEN cur ELSE CHOOSE i \\in files : \\A j \\in files : j <= i\n',
        ],
      ]),
  },
  {
    document: "gateway-catalog-turn-pricing",
    name: "T2 the egress re-reads the table on every request of a turn",
    expectedRules: ["EgressCoversTurn", "EgressHoldsForTurn"],
    mutate: (spec) => swap(spec, [["  /\\ held' = held\n", "  /\\ held' = cur\n"]]),
  },
  {
    document: "gateway-catalog-turn-pricing",
    name: "T3 the restoration fingerprint hashes the catalog's model ceiling",
    expectedRules: ["FingerprintIgnoresCatalog"],
    mutate: (spec) =>
      swap(spec, [["Fingerprint == Configured", "Fingerprint == Snaps[cur].ceiling"]]),
  },
  {
    document: "gateway-catalog-snapshot",
    name: "Keep the window's snapshot high-water mark across a gateway restart",
    expectedRules: ["ClientFollowsRestart"],
    mutate: (spec) => swap(spec, [["\nEpochReset == TRUE", "\nEpochReset == FALSE"]]),
  },
  {
    document: "gateway-catalog-turn-pricing",
    name: "Stamp a turn with a digest whose price file is not written yet",
    expectedRules: ["StampedDigestReadable"],
    mutate: (spec) =>
      swap(spec, [["\nWriteBeforeStamp == TRUE", "\nWriteBeforeStamp == FALSE"]]),
  },
  {
    document: "gateway-catalog-turn-pricing",
    name: "Remove a price file a running turn still names",
    expectedRules: ["StampedDigestReadable"],
    mutate: (spec) =>
      swap(spec, [["\nKeepLiveFiles == TRUE", "\nKeepLiveFiles == FALSE"]]),
  },
  {
    document: "gateway-agent-registry",
    name: "Open a harness without asking the current snapshot",
    expectedRules: ["NoOpenForUnlisted"],
    mutate: (spec) =>
      swap(spec, [["\nOpenChecksRegistry == TRUE", "\nOpenChecksRegistry == FALSE"]]),
  },
  {
    document: "gateway-agent-registry",
    name: "Start a turn on a warm harness without asking the current snapshot",
    expectedRules: ["RetiredGetsNothingNew"],
    mutate: (spec) =>
      swap(spec, [["\nAdmitChecksRegistry == TRUE", "\nAdmitChecksRegistry == FALSE"]]),
  },
  {
    document: "gateway-agent-registry",
    name: "Check the registry, then start the turn in a later step a publish can come between",
    expectedRules: ["RetiredGetsNothingNew"],
    mutate: (spec) => swap(spec, [["\nGuardedStart == TRUE", "\nGuardedStart == FALSE"]]),
  },
  {
    document: "gateway-agent-registry",
    name: "Let a running turn read its agent from each new snapshot",
    expectedRules: ["LiveTurnKeepsItsDriver"],
    mutate: (spec) => swap(spec, [["\nHoldDriver == TRUE", "\nHoldDriver == FALSE"]]),
  },
  {
    document: "gateway-agent-registry",
    name: "Keep an agent listed after its launch digest changed",
    expectedRules: ["NoOpenForUnlisted"],
    mutate: (spec) =>
      swap(spec, [["\nDigestGatesListing == TRUE", "\nDigestGatesListing == FALSE"]]),
  },
  {
    document: "gateway-agent-registry",
    name: "Leave an idle harness of a launch no longer offered after the sweep",
    expectedRules: ["SweptHarnessIsOffered"],
    mutate: (spec) =>
      swap(spec, [["\nSweepEndsStale == TRUE", "\nSweepEndsStale == FALSE"]]),
  },
  {
    document: "gateway-agent-registry",
    name: "Keep the catalog read guard for the life of the spawned process",
    expectedRules: ["GuardOnlyAroundSpawn"],
    mutate: (spec) =>
      swap(spec, [["\nDropGuardAfterSpawn == TRUE", "\nDropGuardAfterSpawn == FALSE"]]),
  },
  {
    document: "gateway-retired-agent-data",
    name: "Refuse to start when an account row names an unlisted agent",
    expectedRules: ["StartupNeverFails"],
    mutate: (spec) =>
      swap(spec, [["\nTolerantStart == TRUE", "\nTolerantStart == FALSE"]]),
  },
  {
    document: "gateway-retired-agent-data",
    name: "Drop account rows of an unlisted agent at start",
    expectedRules: ["RowsSurviveStart"],
    mutate: (spec) =>
      swap(spec, [["\nKeepRetiredRows == TRUE", "\nKeepRetiredRows == FALSE"]]),
  },
  {
    document: "gateway-retired-agent-data",
    name: "Sweep the folders of an unlisted agent's accounts at start",
    expectedRules: ["RetiredAccountKept"],
    mutate: (spec) =>
      swap(spec, [["\nKeepRetiredFolders == TRUE", "\nKeepRetiredFolders == FALSE"]]),
  },
  {
    document: "gateway-retired-agent-data",
    name: "Add the account when a sign-in finishes without asking the current snapshot",
    expectedRules: ["NoAccountForUnlisted"],
    mutate: (spec) =>
      swap(spec, [["\nSignInChecksRegistry == TRUE", "\nSignInChecksRegistry == FALSE"]]),
  },
  {
    document: "gateway-retired-agent-data",
    name: "Mark a deletion final without erasing the unlisted agent's copy",
    expectedRules: ["FinalMeansErased"],
    mutate: (spec) => swap(spec, [["\nOweErasure == TRUE", "\nOweErasure == FALSE"]]),
  },
  {
    document: "gateway-host-agent-runtime-handshake",
    name: "Accept whatever version a host launch reports",
    expectedRules: ["ReadyRunsVerifiedFile"],
    mutate: (spec) =>
      swap(spec, [
        ["CheckReportedIsVerified == TRUE", "CheckReportedIsVerified == FALSE"],
      ]),
  },
  {
    document: "gateway-host-agent-runtime-handshake",
    name: "Hold a host launch to the band instead of the verified version",
    expectedRules: ["ReadyRunsVerifiedFile"],
    mutate: (spec) =>
      swap(spec, [
        [
          "THEN (CheckReportedIsVerified => reported = admittedV)",
          "THEN (CheckReportedIsVerified => Runs(reported, admittedAt, enforce))",
        ],
      ]),
  },
  {
    document: "gateway-host-agent-runtime-handshake",
    name: "Accept an unverified program at any version",
    expectedRules: ["ReadyFitsAdmittedBand"],
    mutate: (spec) =>
      swap(spec, [["CheckUnverifiedBand == TRUE", "CheckUnverifiedBand == FALSE"]]),
  },
  {
    document: "gateway-host-agent-runtime-handshake",
    name: "Run above the tested version without an audit record",
    expectedRules: ["AboveTestedIsAudited"],
    mutate: (spec) =>
      swap(spec, [["AuditAboveTested == TRUE", "AuditAboveTested == FALSE"]]),
  },
]

export const probes = controls.map(checked)
