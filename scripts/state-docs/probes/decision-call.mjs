const call = "desktop-workspace-decision-voice-call"

export const probes = [
  {
    document: call,
    name: "Tool acts on the screen's focus instead of the named ask",
    expectedRules: ["SendsOnlyWhatWasSaid"],
    mutate: (spec) => spec.replace("Target(a) == a", "Target(a) == focus"),
  },
  {
    document: call,
    name: "Voice decides without reading back the choice",
    expectedRules: ["SendsOnlyWhatWasSaid"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ draft[a] = "read_back"\n  /\\ CanVoiceSend(t)',
        '  /\\ draft[a] \\in {"filled", "read_back"}\n  /\\ CanVoiceSend(t)',
      ),
  },
  {
    document: call,
    name: "Voice sends without easy-to-undo limits",
    expectedRules: ["VoiceNeverSendsIrreversible"],
    mutate: (spec) =>
      spec.replace("CanVoiceSend(a) == a = EasyAsk", "CanVoiceSend(a) == TRUE"),
  },
  {
    document: call,
    name: "Undo cancels the held answer without matching the named ask",
    expectedRules: ["UndoActsOnTheNamedAsk"],
    mutate: (spec) =>
      spec.replace("UndoMatches(a) == held = a", "UndoMatches(a) == TRUE"),
  },
  {
    document: call,
    name: "Gateway settles a voice answer without checking the ask still waits",
    expectedRules: ["NeverAnswersAGoneAsk"],
    mutate: (spec) =>
      spec.replace(
        'CanGatewaySettle(a) ==\n  /\\ askState[a] = "waiting"\n  /\\ call = "live"\n  /\\ a = EasyAsk',
        'CanGatewaySettle(a) ==\n  /\\ call = "live"\n  /\\ a = EasyAsk',
      ),
  },
  {
    document: call,
    name: "Call lease never expires",
    expectedRules: ["LeaseExpires"],
    mutate: (spec) =>
      spec
        .replace(
          "LeaseExpire ==\n  /\\ leaseUntil > 0\n  /\\ now >= leaseUntil",
          "LeaseExpire ==\n  /\\ FALSE",
        )
        .replace("  /\\ (leaseUntil = 0 \\/ now < leaseUntil)\n", ""),
  },
  {
    document: call,
    name: "Auto-pick fires while a call lease is live",
    expectedRules: ["NoAutoPickWhileLeaseLive"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ ~LeaseLive\n  /\\ leaseUntil = 0\n  /\\ now >= DueTime",
        "  /\\ now >= DueTime",
      ),
  },
  {
    document: call,
    name: "Auto-pick counts from ask time instead of restarting from call pause end",
    expectedRules: ["WaitRestartsFromPauseEnd"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ now >= DueTime\n  /\\ autoWhileLease'",
        "  /\\ now >= AutoWait\n  /\\ autoWhileLease'",
      ),
  },
]
