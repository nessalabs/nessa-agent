const call = "desktop-workspace-decision-voice-call"

export const probes = [
  {
    document: call,
    name: "The gateway answers a read for any chat",
    expectedRules: ["ReadsStayInBoundChat"],
    mutate: (spec) => spec.replace("IF r.c = Bound /\\ r.e = epoch", "IF r.e = epoch"),
  },
  {
    document: call,
    name: "The window hands a read answer on without its epoch",
    expectedRules: ["NoStaleDelivery"],
    mutate: (spec) =>
      spec.replace(
        'DeliverIf(e) == e = epoch /\\ call = "open"',
        'DeliverIf(e) == call = "open"',
      ),
  },
  {
    document: call,
    name: "The voice fills the draft without the lock guard",
    expectedRules: ["VoiceNeverTouchesALockedDraft"],
    mutate: (spec) =>
      spec.replace(
        'VoiceSelect ==\n  /\\ call = "open" /\\ ask = "waiting" /\\ lock = "open"',
        'VoiceSelect ==\n  /\\ call = "open" /\\ ask = "waiting"',
      ),
  },
  {
    document: call,
    name: "The voice may send the answer",
    expectedRules: ["OnlyPersonSends"],
    mutate: (spec) =>
      spec.replace(
        "\\/ VoiceSelect \\/ PersonPick",
        "\\/ VoiceDecide \\/ VoiceSelect \\/ PersonPick",
      ),
  },
  {
    document: call,
    name: "The call is told the decision settled more than once",
    expectedRules: ["ToldAtMostOnce"],
    mutate: (spec) =>
      spec.replace(
        'call = "open" /\\ ask # "waiting" /\\ told = 0 /\\ told\' = 1',
        'call = "open" /\\ ask # "waiting" /\\ told < 2 /\\ told\' = told + 1',
      ),
  },
  {
    document: call,
    name: "The call opens without the gateway pausing auto-pick",
    expectedRules: ["OpenCallHoldsAutoPick"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ autoPick' = IF autoPick = \"due\" THEN \"paused\" ELSE autoPick\n  /\\ UNCHANGED <<epoch, ask, draft,",
        "  /\\ UNCHANGED <<epoch, ask, autoPick, draft,",
      ),
  },
]
