// Finite safety weakenings for the gateway, native host and relay owners.
// The harness resolves each document through the catalog and never edits its model.
export const probes = [
  {
    document: "gateway-issue-lifecycle",
    name: "Take an agent write without checking the version it read",
    expectedRules: ["NoLateWrite"],
    mutate: (spec) =>
      spec.replace(
        "Accepts(t) == seen[t] = version /\\ t \\in Assigned",
        "Accepts(t) == t \\in Assigned",
      ),
  },
  {
    document: "gateway-issue-lifecycle",
    name: "Close an issue but keep its helpers",
    expectedRules: ["ClosedHasNobody"],
    mutate: (spec) =>
      spec.replace(
        "status' = to /\\ lead' = None /\\ helpers' = {}",
        "status' = to /\\ lead' = None /\\ UNCHANGED helpers",
      ),
  },
  {
    document: "gateway-issue-lifecycle",
    name: "Hand the lead to a helper who stays a helper",
    expectedRules: ["LeadIsNotAHelper"],
    mutate: (spec) =>
      spec.replace(
        "    /\\ helpers' = helpers \\ {t}\n    /\\ status'",
        "    /\\ UNCHANGED helpers\n    /\\ status'",
      ),
  },
  {
    document: "gateway-issue-lifecycle",
    name: "Take the lead back and leave the issue working",
    expectedRules: ["WorkHasALead"],
    mutate: (spec) =>
      spec.replace(
        'status\' = IF status \\in {"working", "review"} THEN "todo" ELSE status',
        "UNCHANGED status",
      ),
  },
  {
    document: "gateway-app-principal-gate",
    name: "Gate not held from the count to the landed effect",
    expectedRules: ["KeptWithinLimit", "BusyWithinLimit"],
    mutate: (spec) =>
      spec
        .replace("            /\\ holder' = k\n", "            /\\ UNCHANGED holder\n")
        .replace(
          '/\\ pc[k] # "idle" /\\ holder = k\n    /\\ IF',
          '/\\ pc[k] # "idle"\n    /\\ IF',
        )
        .replace(
          '    /\\ holder\' = 0 /\\ pc\' = [pc EXCEPT ![k] = "idle"] /\\ target\' = [target EXCEPT ![k] = "none"]\n    /\\ UNCHANGED <<cmds',
          '    /\\ pc\' = [pc EXCEPT ![k] = "idle"] /\\ target\' = [target EXCEPT ![k] = "none"]\n    /\\ UNCHANGED <<holder, cmds',
        ),
  },
  {
    document: "gateway-app-principal-gate",
    name: "Count kept chats from the catalogue, which lists none yet",
    expectedRules: ["KeptWithinLimit"],
    mutate: (spec) => spec.replace("Kept == records", "Kept == {}"),
  },
  {
    document: "gateway-app-principal-gate",
    name: "Count a send busy only once its agent shows it",
    expectedRules: ["BusyWithinLimit"],
    mutate: (spec) =>
      spec.replace('IF how = "send" THEN busy \\cup {c} ELSE busy', "busy"),
  },
  {
    document: "gateway-app-principal-gate",
    name: "A turn owed under its mark looks settled",
    expectedRules: ["BusyWithinLimit"],
    mutate: (spec) =>
      spec.replace(
        "has == work \\cup cmds \\cup (IF loaded THEN owed ELSE {})",
        "has == work \\cup cmds",
      ),
  },
  {
    document: "gateway-app-principal-gate",
    name: "Deferred work (a command, or an ask auto-pick will answer) looks settled",
    expectedRules: ["BusyWithinLimit"],
    mutate: (spec) =>
      spec.replace(
        "has == work \\cup cmds \\cup (IF loaded THEN owed ELSE {})",
        "has == work \\cup (IF loaded THEN owed ELSE {})",
      ),
  },
  {
    document: "gateway-app-principal-gate",
    name: "Seed the gate after a start before the marks are loaded",
    expectedRules: ["BusyWithinLimit"],
    mutate: (spec) =>
      spec.replace("loaded == marksLoaded \\/ ~seeded", "loaded == marksLoaded"),
  },
  {
    document: "gateway-app-principal-teardown",
    name: "Teardown does not wait for calls already admitted",
    expectedRules: ["UninstallLeavesNothing"],
    // Fence and select both take the gate; either alone is enough, so the
    // control removes the wait from both.
    mutate: (spec) =>
      spec
        .replace('/\\ tear = "revoked" /\\ holder = 0', '/\\ tear = "revoked"')
        .replace('/\\ tear = "fenced" /\\ holder = 0', '/\\ tear = "fenced"'),
  },
  {
    document: "gateway-app-principal-teardown",
    name: "Uninstall deletes from the catalogue, which lists none yet",
    expectedRules: ["UninstallLeavesNothing"],
    mutate: (spec) =>
      spec.replace("THEN SettledBusy ELSE Kept", "THEN SettledBusy ELSE {}"),
  },
  {
    document: "gateway-app-principal-teardown",
    name: "Admit after a revoke: no fence flag and no credential check",
    expectedRules: ["UninstallLeavesNothing"],
    mutate: (spec) =>
      spec
        .replace("            /\\ ~fenced\n", "            /\\ TRUE\n")
        .replace(
          '               \\/ /\\ cred = "live"\n',
          "               \\/ /\\ TRUE\n",
        ),
  },
  {
    document: "gateway-app-principal-teardown",
    name: "Stop leaves a turn owed a retry",
    expectedRules: ["RevokeLeavesNothingRunning"],
    mutate: (spec) =>
      spec.replace("    /\\ owed' = owed \\ ends\n", "    /\\ UNCHANGED owed\n"),
  },
  {
    document: "gateway-app-principal-teardown",
    name: "Stop leaves deferred work: commands running, asks still to be auto-picked",
    expectedRules: ["RevokeLeavesNothingRunning"],
    mutate: (spec) =>
      spec.replace("    /\\ cmds' = cmds \\ s\n", "    /\\ UNCHANGED cmds\n"),
  },
  {
    document: "gateway-app-principal-teardown",
    name: "Stop does not select a chat whose only work is deferred",
    expectedRules: ["RevokeLeavesNothingRunning"],
    mutate: (spec) =>
      spec.replace(
        "HasWork == work \\cup owed \\cup cmds \\cup starting",
        "HasWork == work \\cup owed \\cup starting",
      ),
  },
  {
    document: "gateway-app-principal-teardown",
    name: "Stop does not select a chat whose only work is owed a retry",
    expectedRules: ["RevokeLeavesNothingRunning"],
    mutate: (spec) =>
      spec.replace(
        "HasWork == work \\cup owed \\cup cmds \\cup starting",
        "HasWork == work \\cup cmds \\cup starting",
      ),
  },
  {
    document: "gateway-app-principal-teardown",
    name: "Stop does not select a chat whose only work is a command start not yet saved",
    expectedRules: ["RevokeLeavesNothingRunning"],
    mutate: (spec) =>
      spec.replace(
        "HasWork == work \\cup owed \\cup cmds \\cup starting",
        "HasWork == work \\cup owed \\cup cmds",
      ),
  },
  {
    document: "gateway-app-principal-teardown",
    name: "No last pass over commands once the agent is closed",
    expectedRules: ["RevokeLeavesNothingRunning"],
    mutate: (spec) =>
      spec.replace("    /\\ PassCmds(ends)\n", "    /\\ UNCHANGED <<cmds, stale>>\n"),
  },
  {
    document: "gateway-app-principal-teardown",
    name: "A command start begun before a stop's pass still saves",
    expectedRules: ["RevokeLeavesNothingRunning"],
    mutate: (spec) =>
      spec.replace(
        "cmds' = IF c \\in stale THEN cmds ELSE cmds \\cup {c}",
        "cmds' = cmds \\cup {c}",
      ),
  },
  {
    document: "gateway-peer-discovery",
    name: "Announce before the peer's discovery key is installed",
    expectedRules: ["AnnounceOnlyInstalled"],
    mutate: (spec) => spec.replace('present /\\ field = "installed"', "present"),
  },
  {
    document: "gateway-peer-discovery",
    name: "Publish after observing the credential is noncurrent",
    expectedRules: ["PublishOnlyObservedCurrent"],
    // Allow a bad publish while still letting the next refresh withdraw it.
    mutate: (spec) =>
      spec.replace(
        'phase = "Active" /\\ credential = "current")',
        'phase = "Active" /\\ (credential = "current" \\/ ~announced))',
      ),
  },
  {
    document: "gateway-surface-call",
    name: "Dispatch a call the catalog rejects",
    expectedRules: ["CatalogBeforeSend"],
    mutate: (spec) =>
      spec.replace(
        "/\\ call.inCatalog\n    /\\ socket \\notin retired",
        "/\\ socket \\notin retired",
      ),
  },
  {
    document: "gateway-surface-call",
    name: "Return a payload after gateway admission denies the call",
    expectedRules: ["CedarBeforePayload"],
    mutate: (spec) =>
      spec.replace('IF call.cedarAllows THEN "Allowed" ELSE "Denied"', '"Allowed"'),
  },
  {
    document: "gateway-surface-call",
    name: "Settle a call with a mismatched reply ID",
    expectedRules: ["ReplyMustMatch"],
    mutate: (spec) => spec.replace("/\\ idMatches\n", ""),
  },
  {
    document: "gateway-surface-call",
    name: "Send the next call on a retired socket",
    expectedRules: ["LossRetiresSocket"],
    mutate: (spec) => spec.replace("/\\ socket \\notin retired\n", ""),
  },
  {
    document: "gateway-surface-call",
    name: "Report a lost passphrase change as an ordinary transport error",
    expectedRules: ["LostVaultIsUnconfirmed"],
    mutate: (spec) =>
      spec.replace(
        'IF call.vaultChange THEN "VaultUnconfirmed" ELSE "TransportError"',
        '"TransportError"',
      ),
  },
  {
    document: "gateway-same-person",
    name: "Accept a true choice from an Integration principal",
    expectedRules: ["HumanChoiceOnly"],
    mutate: (spec) => spec.replace('/\\ ~choice \\/ principal = "Human"\n', ""),
  },
  {
    document: "gateway-same-person",
    name: "Publish attribution without its audit",
    expectedRules: ["LinkNeedsActivationAndAudit"],
    mutate: (spec) => spec.replace("linkAudit' = TRUE", "linkAudit' = FALSE"),
  },
  {
    document: "gateway-same-person",
    name: "Publish attribution before the credential is issued",
    expectedRules: ["LinkNeedsActivationAndAudit"],
    mutate: (spec) =>
      spec.replace(
        '/\\ phase = "LinkOwed"\n    /\\ SaveLink',
        '/\\ (phase = "LinkOwed" \\/ (phase = "ChoiceSaved" /\\ samePerson))\n    /\\ SaveLink',
      ),
  },
  {
    document: "gateway-same-person",
    name: "Replace the original removal cause on retry",
    expectedRules: ["RemovalKeepsCause"],
    mutate: (spec) =>
      spec.replace("removalReceipt' = endCause", 'removalReceipt\' = "Expired"'),
  },
  {
    document: "gateway-same-person",
    name: "Replay a consumed choice after clock rollback",
    expectedRules: ["RetiredChoiceStaysConsumed"],
    mutate: (spec) =>
      spec.replace('/\\ removalReceipt = "None"\n    /\\ SaveLink', "/\\ SaveLink"),
  },
  {
    document: "gateway-same-person",
    name: "Let attribution admit an unshared read",
    expectedRules: ["AttributionNeverGrantsRead"],
    mutate: (spec) =>
      spec.replace("allowed |-> granted", "allowed |-> granted \\/ linked"),
  },
  {
    document: "gateway-same-person",
    name: "Return attribution for a different grant binding",
    expectedRules: ["AttributionMatchesBinding"],
    mutate: (spec) =>
      spec.replace("granted /\\ linked /\\ bindingMatches", "granted /\\ linked"),
  },
  {
    document: "gateway-pool-membership",
    name: "Retain a completed endpoint in the pool registry",
    expectedRules: ["RegistryFits"],
    mutate: (spec) => spec.replace("members' = members \\ {c}", "UNCHANGED members"),
  },
  {
    document: "gateway-pool-membership",
    name: "Skip registration on successful admission",
    expectedRules: ["EveryPermitCanBeWoken"],
    mutate: (spec) =>
      spec.replace("members' = (members \\cap retained) \\cup {c}", "UNCHANGED members"),
  },
  {
    document: "gateway-cloud-box-sleep",
    name: "Drain while work runs",
    expectedRules: ["NoWorkAtStop"],
    mutate: (spec) =>
      spec.replace("IF work\n              THEN", "IF FALSE\n              THEN"),
  },
  {
    document: "gateway-cloud-box-sleep",
    name: "Start the box gateway again outside the box service",
    expectedRules: ["StopOnlyWhileDrained", "NoWorkAtStop"],
    mutate: (spec) =>
      spec.replace(`gw' = "Down" /\\ work' = FALSE`, `gw' = "Open" /\\ work' = FALSE`),
  },
  {
    document: "gateway-cloud-box-sleep",
    name: "Wake a box whose stop has not settled",
    expectedRules: ["StopOnlyWhileDrained", "NoEarlierStopAfterWake"],
    mutate: (spec) => spec.replace('/\\ ~woke /\\ receipt # "Stopping"', "/\\ ~woke"),
  },
  {
    document: "gateway-cloud-box-sleep",
    name: "Record sleep when the provider answers",
    expectedRules: ["PhysicalStopBeforeReceipt"],
    mutate: (spec) =>
      spec.replace(
        'req\' = "Live" /\\ phase\' = "Settling"\n           /\\ UNCHANGED <<gw, work, lost, vm, receipt, woke>>',
        'req\' = "Live" /\\ phase\' = "Settling" /\\ receipt\' = "Sleeping"\n           /\\ UNCHANGED <<gw, work, lost, vm, woke>>',
      ),
  },
  {
    document: "gateway-cloud-box-sleep",
    name: "Settle a stop before its deadline",
    expectedRules: ["StopOnlyWhileDrained", "NoEarlierStopAfterWake"],
    mutate: (spec) =>
      spec.replace('/\\ phase = "Settling" /\\ req # "Live"', '/\\ phase = "Settling"'),
  },
  {
    document: "host-startup-save-provider-credentials-and-download-a-runtime",
    name: "Write a provider key without acknowledged intent",
    expectedRules: ["IntentBeforeEffect"],
    mutate: (spec) =>
      spec
        .replaceAll("intent' = (phase' = \"Write\")", "intent' = FALSE")
        .replaceAll('/\\ intent /\\ phase\' = "Outcome"', '/\\ phase\' = "Outcome"'),
  },
  {
    document: "gateway-background-tasks",
    name: "Finish continuation delivery before a task outcome exists",
    expectedRules: ["OutcomeBeforeDelivery"],
    mutate: (spec) =>
      spec.replaceAll('outcome # "None" /\\ delivery', "TRUE /\\ delivery"),
  },
  {
    document: "gateway-attachments-upload-an-image-and-retry-a-failed-upload",
    name: "Retarget an upload when the active tab changes",
    expectedRules: ["CapturedTarget"],
    mutate: (spec) =>
      spec.replaceAll(
        "UNCHANGED <<phase,present,target,staged>>",
        "target' = activeTab /\\ UNCHANGED <<phase,present,staged>>",
      ),
  },
  {
    document: "runtime-download",
    name: "Keep stale runtime offers after an uncertain installation",
    expectedRules: ["FreshOffers"],
    mutate: (spec) =>
      spec.replaceAll(
        "offers' = FALSE /\\ floor' = read",
        "offers' = TRUE /\\ floor' = read",
      ),
  },
  {
    document: "github-webhooks",
    name: "Read an inbox after a denied policy decision",
    expectedRules: ["PrivateRead"],
    mutate: (spec) => spec.replaceAll("/\\ audited /\\ allowed /\\", "/\\ audited /\\"),
  },
  {
    document: "gateway-webhook-foundation",
    name: "Allow a sixth delivery attempt",
    expectedRules: ["AttemptBound"],
    mutate: (spec) => spec.replaceAll("< 5", "< 6"),
  },
  {
    document: "gateway-webhook-admission",
    name: "Acquire a grant without its credential fence",
    expectedRules: ["PartialOrder", "CheckedOwnsFences"],
    mutate: (spec) => spec.replaceAll("credential' = TRUE", "credential' = FALSE"),
  },
  {
    document: "gateway-webhook-issuance",
    name: "Issue a credential before reserving its intent",
    expectedRules: ["ReservationBeforeIssue"],
    mutate: (spec) =>
      spec
        .replaceAll("intent' = TRUE", "intent' = FALSE")
        .replaceAll("/\\ intent /\\ issued", "/\\ issued"),
  },
  {
    document: "gateway-webhook-outbox",
    name: "POST without durable Sending ownership",
    expectedRules: ["PersistBeforePost"],
    mutate: (spec) => spec.replaceAll("sendingSaved' = TRUE", "sendingSaved' = FALSE"),
  },
  {
    document: "gateway-record-reads",
    name: "Release capacity while a timed out source is still running",
    expectedRules: ["RetainedUntilJoin"],
    mutate: (spec) =>
      spec.replaceAll(
        "caller' = FALSE /\\ UNCHANGED <<lease,joined>>",
        "caller' = FALSE /\\ lease' = \"None\" /\\ UNCHANGED joined",
      ),
  },
  {
    document: "gateway-github-reads",
    name: "Return an answer on a refused read",
    expectedRules: ["RefusalHasNoAnswer"],
    mutate: (spec) =>
      spec.replaceAll(
        'phase\' = "Refused" /\\ UNCHANGED <<generation,captured,stopped,answered>>',
        "phase' = \"Refused\" /\\ answered' = TRUE /\\ UNCHANGED <<generation,captured,stopped>>",
      ),
  },
  {
    document: "local-vault",
    name: "Publish an unlocked key after its owner closes",
    expectedRules: ["LiveOwner"],
    mutate: (spec) =>
      spec.replaceAll("/\\ key /\\ ownerLive /\\ generation", "/\\ key /\\ generation"),
  },
  {
    document: "gateway-attachments-attach-files-with-the-picker-or-clipboard",
    name: "Redeem one native ticket twice",
    expectedRules: ["SingleUse"],
    mutate: (spec) => spec.replaceAll("reads' = reads + 1", "reads' = 2"),
  },
  {
    document: "surface-session-supervision",
    name: "Keep a usable handle while reconnecting",
    expectedRules: ["PublishedOnlyOwned"],
    mutate: (spec) =>
      spec.replaceAll(
        "phase' = \"Reconnecting\" /\\ handle' = FALSE",
        "phase' = \"Reconnecting\" /\\ handle' = TRUE",
      ),
  },
  {
    document: "gateway-startup-observation",
    name: "Publish host state without delivered observation evidence",
    expectedRules: ["HostHasEvidence"],
    mutate: (spec) => spec.replaceAll("delivered' = TRUE", "delivered' = FALSE"),
  },
  {
    document: "host-startup-complete-setup-choose-an-agent-and-learn-the-shortcut",
    name: "Select an agent without a ready report",
    expectedRules: ["PickerHasReadyChoice"],
    mutate: (spec) =>
      spec.replaceAll(
        'phase = "Agent" /\\ ready /\\ chosen',
        'phase = "Agent" /\\ chosen',
      ),
  },
  {
    document:
      "gateway-attachments-have-a-large-or-unfamiliar-image-normalized-and-kept-once",
    name: "Confirm a hold without acknowledged creation audit",
    expectedRules: ["AuditBeforeConfirm"],
    mutate: (spec) =>
      spec.replaceAll("audited' = (phase' = \"Audited\")", "audited' = FALSE"),
  },
  {
    document:
      "gateway-attachments-wait-for-a-cloud-file-without-attaching-it-to-another-tab",
    name: "Attach a completed read to the currently selected tab",
    expectedRules: ["OriginalConversation"],
    mutate: (spec) => spec.replaceAll("THEN captured ELSE 0", "THEN active ELSE 0"),
  },
  {
    document: "host-startup-sign-in-restore-renew-and-sign-out-in-the-browser",
    name: "Keep local access while server logout is pending",
    expectedRules: ["LocalTeardownFirst"],
    mutate: (spec) => spec.replaceAll("local' = FALSE", "local' = TRUE"),
  },
  {
    document: "host-startup-launch-and-choose-the-first-surface",
    name: "Start a gateway without required host composition",
    expectedRules: ["RequiredBeforeGateway", "RefusalSurface"],
    mutate: (spec) =>
      spec.replace(
        'StartGateway ==\n  /\\ phase = "Ready"\n  /\\ required',
        'StartGateway ==\n  /\\ phase \\in {"Ready", "Refused"}',
      ),
  },
  {
    document: "host-startup-launch-and-choose-the-first-surface",
    name: "Compose even when the packaged launch location requires installation",
    expectedRules: ["InstallLocationNeverComposes"],
    mutate: (spec) =>
      spec.replace(
        'IF location = "InstallLocation" THEN "InstallRequired" ELSE "Composing"',
        '"Composing"',
      ),
  },
  {
    document: "host-startup-launch-and-choose-the-first-surface",
    name: "Show the desktop on either refusal route",
    expectedRules: ["RefusalSurface", "InstallRefusalSurface"],
    mutate: (spec) =>
      spec.replace(
        'IF phase = "InstallRequired" THEN "InstallPrompt" ELSE "Refusal"',
        '"Desktop"',
      ),
  },
  {
    document: "gateway-conversation",
    name: "Erase local history before deletion audit acknowledges",
    expectedRules: ["ErasurePrerequisites"],
    mutate: (spec) =>
      spec
        .replaceAll("audit' = TRUE", "audit' = FALSE")
        .replaceAll("/\\ audit /\\ erased", "/\\ erased"),
  },
  {
    document: "gateway-external-events",
    name: "Dispatch the same event identity twice",
    expectedRules: ["OneEventIdentity", "AckIsDispatch"],
    mutate: (spec) => spec.replaceAll("dispatches' = 1", "dispatches' = 2"),
  },
  {
    document: "github-relay-live-selection",
    name: "Remove selected events without deletion evidence",
    expectedRules: ["DeletionEvidence"],
    mutate: (spec) => spec.replaceAll("audit' = TRUE", "audit' = FALSE"),
  },
  {
    document: "gateway-attachments-send-a-non-image-file-by-path-and-approve-its-read",
    name: "Dispatch a named path before durable naming evidence",
    expectedRules: ["EvidenceBeforeDispatch"],
    mutate: (spec) =>
      spec
        .replaceAll("saved' = (phase' = \"Admit\")", "saved' = FALSE")
        .replaceAll("/\\ saved /\\ dispatched", "/\\ dispatched"),
  },
  {
    document: "gateway-attachments-send-an-uploaded-file-from-the-phone",
    name: "Place an uploaded file before recording Asked evidence",
    expectedRules: ["AskBeforeEffect"],
    mutate: (spec) =>
      spec
        .replaceAll("asked' = TRUE", "asked' = FALSE")
        .replaceAll('/\\ asked /\\ phase\' = "Observed"', '/\\ phase\' = "Observed"'),
  },
  {
    document: "gateway-attachments-preview-or-remove-a-draft-attachment",
    name: "Release local bytes while draft or preview still needs them",
    expectedRules: ["RetainWhileNeeded"],
    mutate: (spec) => spec.replaceAll("~draft /\\ ~preview /\\ retained", "retained"),
  },
  ...[
    [
      "Accept a plan for a different fingerprint",
      "AcceptedPlanIsCorrelated",
      '    /\\ candidate = "Correlated"\n',
      '    /\\ (candidate = "Correlated" \\/ (candidate = "WrongFingerprint" /\\ owner = "Current" /\\ identity = "Match"))\n',
    ],
    [
      "Publish early Ready before the plan is acknowledged",
      "ReadyNeedsPlan",
      '    /\\ stage.plan = "Accepted"\n    /\\ identity = "Match"',
      '    /\\ stage.plan # "Refused"\n    /\\ identity = "Match"',
    ],
    [
      "Publish Ready without matching the live service",
      "ReadyNeedsIdentity",
      '    /\\ identity = "Match"\n    /\\ owner = "Current"',
      '    /\\ owner = "Current"',
    ],
    [
      "Attempt dispatch after a refused plan",
      "PlanBeforeCopy",
      '    /\\ stage.launches = 0\n    /\\ stage.plan = "Accepted"\n    /\\ \\/ stage\' = [stage EXCEPT !.launches = 1, !.worker = "Running",',
      '    /\\ stage.launches = 0\n    /\\ \\/ /\\ stage.plan = "Accepted"\n          /\\ stage\' = [stage EXCEPT !.launches = 1, !.worker = "Running",',
    ],
    [
      "Dispatch the copy before deciding and releasing early Ready",
      "EarlyDecisionBeforeLaunch",
      '    /\\ stage.early # "Undecided"\n',
      "",
    ],
    [
      "Record an outcome from a finished progress bar rather than a worker result",
      "CompletionNeedsResult",
      '    /\\ stage.result # "None"',
      '    /\\ (stage.result # "None" \\/ stage.progress = "Settled")',
    ],
    [
      "Change the Ready revision when the copy progress bar settles",
      "EarlyReadySurvivesProgress",
      '!.progress = "Settled"]',
      '!.progress = "Settled", !.revision = @ + 1]',
    ],
    [
      "Leave early Ready in place after outcome acknowledgement fails",
      "FailedAuditReplacesEarlyReady",
      'ELSE IF identity = "Match" /\\ ~AuditFailed THEN',
      'ELSE IF identity = "Match" /\\ stage.completion # "Rejected" /\\ stage.observation # "Rejected" /\\ stage.plan # "Refused" THEN',
    ],
    [
      "Fail a matching gateway after an acknowledged physical copy failure",
      "AcknowledgedWorkerFailureKeepsReady",
      'ELSE IF identity = "Match" /\\ ~AuditFailed THEN',
      'ELSE IF identity = "Match" /\\ ~AuditFailed /\\ stage.result # "Failed" THEN',
    ],
    [
      "Let maintenance prune while the copy still holds the label lock",
      "NoPruneDuringCopy",
      "    /\\ ~stage.labelLock\n",
      "",
    ],
    [
      "Replay a stage launch while recovering an interrupted plan",
      "RecoveryDoesNotReplay",
      '!.recovery = "Observed"]',
      '!.recovery = "Observed", !.launches = @ + 1]',
    ],
    [
      "Prune a directory when settling an interrupted staging plan",
      "RecoveryDoesNotPrune",
      '!.recovery = "Observed"]',
      '!.recovery = "Observed", !.prune = "Recovery"]',
    ],
  ].map(([name, rule, before, after]) => ({
    document: "host-startup-recover-or-update-the-managed-gateway",
    name,
    expectedRules: [rule],
    mutate: (spec) => spec.replace(before, after),
  })),
  {
    document: "host-startup-bootstrap-and-diagnose-access-through-the-cli",
    name: "Choose the wider requested or caller credential lifetime",
    expectedRules: ["LifetimeCapped"],
    mutate: (spec) =>
      spec.replaceAll(
        "IF requested < callerExpiry THEN requested ELSE callerExpiry",
        "IF requested > callerExpiry THEN requested ELSE callerExpiry",
      ),
  },
  {
    document: "gateway-device-pairing",
    name: "remove canonical current holding guard",
    expectedRules: ["ActiveNeedsCurrentReceiver"],
    mutate: (spec) => spec.replace('/\\ current = "Held" /\\ proof', "/\\ proof"),
  },
  {
    document: "gateway-device-pairing",
    name: "remove fresh publication admission",
    expectedRules: ["FreshPublication"],
    mutate: (spec) => spec.replace("/\\ admission = revision /\\ proof", "/\\ proof"),
  },
  {
    document: "gateway-device-pairing",
    name: "remove exact approved key guard",
    expectedRules: ["ExactApprovedKey"],
    mutate: (spec) => spec.replace("/\\ key = claimed /\\ approved", "/\\ approved"),
  },
  {
    document: "gateway-parent-stop",
    name: "remove root digest restoration guard",
    expectedRules: ["ExactCapturedEffects"],
    mutate: (spec) =>
      spec.replace(
        "/\\ rootDigest = ({1} \\cup children) /\\ validated",
        "/\\ validated",
      ),
  },
  {
    document: "gateway-parent-stop",
    name: "decline attempted without confirmed receipt",
    expectedRules: ["ReceiptBeforeDecline"],
    mutate: (spec) =>
      spec.replace(
        "target \\in confirmed \\ declined",
        "target \\in attempted \\ declined",
      ),
  },
  {
    document:
      "gateway-attachments-paste-text-or-code-and-inspect-the-full-pasted-payload",
    name: "retarget viewer to another tab",
    expectedRules: ["ViewerRetainsPayload"],
    mutate: (spec) => spec.replace("owner' = active", "owner' = 3 - active"),
  },
  {
    document:
      "gateway-attachments-understand-an-attachment-refusal-and-choose-a-useful-recovery",
    name: "dismiss attempt clears independent draft fact",
    expectedRules: ["DismissDoesNotResolveFact"],
    mutate: (spec) =>
      spec
        .replace(
          "notice' = [notice EXCEPT ![target] = FALSE] /\\ answered'",
          "fact' = FALSE /\\ notice' = [notice EXCEPT ![target] = FALSE] /\\ answered'",
        )
        .replace(
          "UNCHANGED <<active,scope,fact,resolved>>\nRestoreDraft",
          "UNCHANGED <<active,scope,resolved>>\nRestoreDraft",
        ),
  },
  {
    document: "gateway-drive-tool-admission",
    name: "Steer after saving without rechecking the current grant revision",
    expectedRules: ["NativeSteerRechecksRevision"],
    mutate: (spec) =>
      spec.replace('phase = "Recheck" /\\ current = admitted', 'phase = "Recheck"'),
  },
  {
    document: "gateway-drive-tool-admission",
    name: "Run a granted tool without acknowledged decision audit",
    expectedRules: ["ToolEffectHasDecisionAudit"],
    mutate: (spec) =>
      spec
        .replace("audited' = TRUE", "audited' = FALSE")
        .replace(
          'decision = "Allow" /\\ audited /\\ effect',
          'decision = "Allow" /\\ effect',
        ),
  },
  {
    document: "gateway-drive-tool-admission",
    name: "Save a Drive turn under a replaced grant revision",
    expectedRules: ["SaveUsesHeldRevision"],
    mutate: (spec) =>
      spec.replace("retained /\\ current = admitted /\\ held", "retained /\\ held"),
  },
  {
    document: "gateway-record-read-discovery",
    name: "Charge an occupied cache checkout as a validating discovery step",
    expectedRules: ["OccupiedDoesNotSpendSteps"],
    mutate: (spec) =>
      spec.replace(
        'phase\' = "Waiting" /\\ UNCHANGED <<started,elapsed,steps,validated,targetOccupied,otherOccupied,held>>',
        "phase' = \"Waiting\" /\\ steps' = steps + 1 /\\ UNCHANGED <<started,elapsed,validated,targetOccupied,otherOccupied,held>>",
      ),
  },
  {
    document: "gateway-record-read-discovery",
    name: "Expire the discovery work budget before its worker starts",
    expectedRules: ["QueueDoesNotSpendWorkBudget"],
    mutate: (spec) =>
      spec.replace(
        'Elapse == /\\ started /\\ ~elapsed /\\ phase \\in {"Discovering","Waiting"}',
        "Elapse == /\\ ~elapsed",
      ),
  },
  {
    document: "gateway-record-read-discovery",
    name: "Wait for an unrelated occupied stream before retrying this free stream",
    expectedRules: ["OwnStreamCanResume"],
    mutate: (spec) =>
      spec.replace(
        'Resume == /\\ phase = "Waiting" /\\ ~targetOccupied /\\ ~elapsed',
        'Resume == /\\ phase = "Waiting" /\\ ~targetOccupied /\\ ~otherOccupied /\\ ~elapsed',
      ),
  },
  {
    document: "gateway-record-read-discovery",
    name: "Release source capacity while waiting on occupied discovery",
    expectedRules: ["CapacityUntilSourceJoin"],
    mutate: (spec) =>
      spec.replace(
        'phase\' = "Waiting" /\\ UNCHANGED <<started,elapsed,steps,validated,targetOccupied,otherOccupied,held>>',
        "phase' = \"Waiting\" /\\ held' = FALSE /\\ UNCHANGED <<started,elapsed,steps,validated,targetOccupied,otherOccupied>>",
      ),
  },
  {
    document: "gateway-output-unpublish",
    name: "Let go of the hold after the session lock is released",
    expectedRules: ["UnpublishLeavesNothing"],
    mutate: (spec) =>
      spec
        .replace("Tries == 2", "Tries == 1")
        .replace('    /\\ lock\' = "un"\n', "    /\\ UNCHANGED lock\n")
        .replace('    /\\ un = "removed" /\\ lock = "un"\n', '    /\\ un = "removed"\n')
        .replace(
          '    /\\ lock\' = "none"\n    /\\ un\' = "done"',
          '    /\\ UNCHANGED lock\n    /\\ un\' = "done"',
        ),
  },
  {
    document: "gateway-output-unpublish",
    name: "Record without checking the hold is still there",
    expectedRules: ["RecordedIsHeld"],
    mutate: (spec) =>
      spec
        .replace(
          "/\\ records' = IF FileOf[p] \\in held THEN records \\cup {p} ELSE records",
          "/\\ records' = records \\cup {p}",
        )
        .replace("/\\ since' = (since \\/ FileOf[p] \\in held)", "/\\ since' = TRUE"),
  },
  {
    document: "gateway-output-unpublish",
    name: "Let go of bytes a prompt still names",
    expectedRules: ["NamedIsHeld"],
    mutate: (spec) =>
      spec
        .replace("Tries == 2", "Tries == 1")
        .replace(
          "LET asked == {g \\in owed \\cup {target} : ~Owned(g)} \\ failed",
          "LET asked == {g \\in owed \\cup {target} : ~\\E p \\in records : FileOf[p] = g} \\ failed",
        ),
  },
  {
    document: "gateway-output-unpublish",
    name: "Let go of bytes another name still shows",
    expectedRules: ["RecordedIsHeld"],
    mutate: (spec) =>
      spec.replace(
        "Owned(g) == g \\in named \\/ \\E p \\in records : FileOf[p] = g",
        "Owned(g) == g \\in named",
      ),
  },
  {
    document: "gateway-output-unpublish",
    name: "Remove only the file, leaving its name's older version",
    expectedRules: ["UnpublishLeavesNothing"],
    mutate: (spec) =>
      spec.replace(
        "Removed(f) == {p \\in records : FileOf[p] = f \\/ NameOf[p] \\in NamesOf(f)}",
        "Removed(f) == {p \\in records : FileOf[p] = f}",
      ),
  },
  {
    document: "gateway-output-unpublish",
    name: "Remove the records but keep the hold",
    expectedRules: ["UnpublishLeavesNothing", "NoHoldForgotten"],
    mutate: (spec) => spec.replace("/\\ held' = held \\ asked", "/\\ UNCHANGED held"),
  },
  {
    document: "gateway-output-unpublish",
    name: "Forget the files a failed release left owed",
    expectedRules: ["NoHoldForgotten"],
    mutate: (spec) =>
      spec.replace(
        "/\\ owed' = (owed \\cap failed) \\ {g \\in owed : Owned(g)}",
        "/\\ owed' = {}",
      ),
  },
  {
    document: "gateway-output-unpublish",
    name: "Remove without saving the files it leaves owed",
    expectedRules: ["NoHoldForgotten"],
    mutate: (spec) =>
      spec.replace(
        "/\\ owed' = owed \\cup {g \\in {FileOf[p] : p \\in Removed(f)} :",
        "/\\ owed' = owed \\cap {g \\in {FileOf[p] : p \\in Removed(f)} :",
      ),
  },
  {
    document: "gateway-parent-stop-children",
    name: "Refuse a Stop for a lifetime whose conversation was never made",
    expectedRules: ["StopIsAnswered"],
    mutate: (spec) =>
      spec.replace("Unreadable == FALSE", 'Unreadable == life = "open" /\\ ~made'),
  },
  {
    document: "gateway-parent-stop-children",
    name: "Refuse a Stop for a conversation made with no history yet",
    expectedRules: ["StopIsAnswered"],
    mutate: (spec) =>
      spec.replace(
        "Unreadable == FALSE",
        'Unreadable == life = "open" /\\ made /\\ ~written',
      ),
  },
  {
    document: "gateway-parent-stop-children",
    name: "Stop the parent without its running thread",
    expectedRules: ["StoppedEndsTheFamily"],
    mutate: (spec) =>
      spec.replace(
        'turn\' = IF Reached /\\ turn = "running" THEN "ended" ELSE turn',
        "turn' = turn",
      ),
  },
  {
    document: "gateway-model-change-settle",
    name: "Open an agent without settling a pending model change",
    expectedRules: ["NoWrongModelOpen"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ LET settled == IF req = "pending" THEN sdk ELSE meta',
        "  /\\ LET settled == meta",
      ),
  },
  {
    document: "gateway-model-change-settle",
    name: "Answer uncertain on the first refused usage-limit claim",
    expectedRules: ["AppliedIsAnsweredApplied"],
    mutate: (spec) => spec.replace("  /\\ tries = Attempts\n", "  /\\ tries >= 1\n"),
  },
]
