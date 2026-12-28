const document = "sdk-retry-row"

export const probes = [
  {
    document,
    name: "Show a try's failure while the gateway will send it again",
    expectedRules: ["NoFailureWhileOwed"],
    mutate: (spec) =>
      spec.replace(
        'IF RetryOwed THEN "waiting"\n  ELSE IF NotSent THEN "unsent"\n  ELSE IF Shown \\in {"passing", "final"} THEN "failed"',
        'IF Shown \\in {"passing", "final"} THEN "failed"\n  ELSE IF RetryOwed THEN "waiting"\n  ELSE IF NotSent THEN "unsent"',
      ),
  },
  {
    document,
    name: "Resume past the chain's last successor",
    expectedRules: ["TypeOK"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ Len(tries) <= MaxResumes\n",
        "  /\\ Len(tries) <= MaxResumes + 1\n",
      ),
  },
  {
    document,
    name: "Keep waiting on a failure a newer message moved past",
    expectedRules: ["FinalFailureShown"],
    mutate: (spec) =>
      spec.replace(
        "RetryOwed == HistoryOwed /\\ ~spent",
        "RetryOwed == Latest \\in LeavesWork /\\ Len(tries) <= MaxResumes /\\ ~declined /\\ ~spent",
      ),
  },
  {
    document,
    name: "Draw a failure under the reply as well as in the caption",
    expectedRules: ["OneRow"],
    mutate: (spec) =>
      spec.replace(
        "FailedUnderReply == FALSE",
        'FailedUnderReply == Latest \\in {"passing", "final"} /\\ ~RetryOwed',
      ),
  },
  {
    document,
    name: "Publish the history's owed mark after the retry loop gave up",
    expectedRules: ["WaitingIsOwed"],
    mutate: (spec) =>
      spec.replace("RetryOwed == HistoryOwed /\\ ~spent", "RetryOwed == HistoryOwed"),
  },
  {
    document,
    name: "Read a try's status from its last edge, so a later NotResumed turns a failure into a stop",
    expectedRules: ["EndKept", "FinalFailureShown"],
    mutate: (spec) =>
      spec.replace(
        'Shown == IF EndingStage = "cancelled" THEN "stopped" ELSE Latest',
        'Shown == IF LastStage = "cancelled" THEN "stopped" ELSE Latest',
      ),
  },
  {
    document,
    name: "Record NotResumed on a try that did not end owing work",
    expectedRules: ["DeclinedIsEnded"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ Latest \\in LeavesWork /\\ Len(tries) = MaxResumes + 1\n  /\\ ~moved /\\ ~declined\n",
        "  /\\ Len(tries) = MaxResumes + 1\n  /\\ ~moved /\\ ~declined\n",
      ),
  },
  {
    document,
    name: "Say a message was not sent though an earlier try reached the agent",
    expectedRules: ["NotSentIsTrue"],
    mutate: (spec) =>
      spec.replace(
        'NeverGiven == \\A i \\in 1..Len(tries) : tries[i] = "unsent"',
        'NeverGiven == Latest = "unsent"',
      ),
  },
  {
    document,
    name: "Say a message was not sent while the history still sends it",
    expectedRules: ["NotSentIsTrue"],
    mutate: (spec) =>
      spec.replace("NotSent == NeverGiven /\\ moved", "NotSent == NeverGiven"),
  },
  {
    document,
    name: "Say a message was not sent after somebody decided to leave it",
    expectedRules: ["NotSentIsTrue"],
    mutate: (spec) =>
      spec.replace("NeverGiven /\\ moved /\\ ~declined", "NeverGiven /\\ ~HistoryOwed"),
  },
]
