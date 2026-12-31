const page = "gateway-agent-view"

const safetyOnly = (spec) =>
  spec
    .replace(/^EveryPressIsAnswered ==[^]*?\n\n/m, "EveryPressIsAnswered == []TypeOK\n\n")
    .replace(
      /^AcceptedPressIsNeverLost ==[^]*?\n\n/m,
      "AcceptedPressIsNeverLost == []TypeOK\n\n",
    )
    .replace(/^AnsweredNeverSticks ==[^]*?\n\n/m, "AnsweredNeverSticks == []TypeOK\n\n")

const breaks = [
  {
    document: page,
    name: "Accept a press for a version the person did not have on screen",
    expectedRules: ["OnlyWhatWasOnScreen"],
    mutate: (spec) => spec.replace("  /\\ sent[r] = revision\n", "  /\\ TRUE\n"),
  },
  {
    document: page,
    name: "Accept a second press on a view that is already answered",
    expectedRules: ["OnlyWhatWasOnScreen", "OnePressPerRevision"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ status = "open"\n  /\\ sent[r] = revision\n',
        '  /\\ status \\in {"open", "answered"}\n  /\\ sent[r] = revision\n',
      ),
  },
  {
    document: page,
    name: "Reopen an answered view without a new version, so a held press answers again",
    expectedRules: ["OnePressPerRevision"],
    mutate: (spec) =>
      spec.replace(
        "            /\\ revision' = revision + 1\n            /\\ answeredBy' = None\n",
        "            /\\ revision' = revision\n            /\\ answeredBy' = None\n",
      ),
  },
  {
    document: page,
    name: "Let the end of an older press reopen a view answered by a newer one",
    expectedRules: ["AnsweredNamesItsLiveTurn", "EndedStaysEnded"],
    mutate: (spec) =>
      spec.replace("  /\\ IF answeredBy = r\n", '  /\\ IF status = "ended"\n'),
  },
  {
    document: page,
    name: "Open a card again after its text went out",
    expectedRules: ["SentStaysClosed"],
    mutate: (spec) => spec.replace('IF r \\in Sending THEN "sent" ELSE "open"', '"open"'),
  },
  {
    document: page,
    name: "Forget the turn a saved press still owes after a restart",
    expectedRules: ["OwedTurnCanStart", "AnsweredCanOpenAgain"],
    mutate: (spec) =>
      spec.replace('  /\\ turn[r] = "owed"\n', '  /\\ turn[r] = "forgotten"\n'),
  },
  {
    document: page,
    name: "Start a turn for a press that was refused",
    expectedRules: ["TurnOnlyForAcceptedPress"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ receipt' = [receipt EXCEPT ![r] = "changed"]
  /\\ UNCHANGED <<revision, status, answeredBy, everEnded, sent, admittedAt,
                 pressedOn, turn, chat, gateway>>
`,
        `  /\\ receipt' = [receipt EXCEPT ![r] = "changed"]
  /\\ turn' = [turn EXCEPT ![r] = IF chat = "live" /\\ r \\in Sending THEN "owed" ELSE @]
  /\\ UNCHANGED <<revision, status, answeredBy, everEnded, sent, admittedAt,
                 pressedOn, chat, gateway>>
`,
      ),
  },
  {
    document: page,
    name: "Leave the queued turns of a deleted chat",
    expectedRules: ["NothingRunsInADeletedChat"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ turn\' = [r \\in Requests |-> IF turn[r] = None THEN None ELSE "over"]\n',
        "  /\\ turn' = turn\n",
      ),
  },
  {
    document: page,
    name: "Answer the same press again when it is sent again",
    expectedRules: ["OneAnswerPerPress"],
    mutate: (spec) =>
      safetyOnly(
        spec.replace(
          "  /\\ sent[r] > 0\n  /\\ receipt[r] = None\n  /\\ \\/ chat",
          '  /\\ sent[r] > 0\n  /\\ receipt[r] # "accepted"\n  /\\ \\/ chat',
        ),
      ),
  },
]

export const probes = breaks.map((probe) => ({
  ...probe,
  mutate: (spec) => {
    const broken = probe.mutate(spec)
    return broken === spec ? spec : safetyOnly(broken)
  },
}))
