const document = "sdk-retry-row"

export const probes = [
  {
    document,
    name: "Show a try's failure while the gateway will send it again",
    expectedRules: ["NoFailureWhileOwed"],
    mutate: (spec) =>
      spec.replace("ShowsTerminal == ~RetryOwed", "ShowsTerminal == TRUE"),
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
        'RetryOwed == Latest = "passing" /\\ Len(tries) <= MaxResumes /\\ ~declined /\\ ~spent',
      ),
  },
  {
    document,
    name: "Publish the history's owed mark after the retry loop gave up",
    expectedRules: ["WaitingIsOwed"],
    mutate: (spec) =>
      spec.replace("RetryOwed == HistoryOwed /\\ ~spent", "RetryOwed == HistoryOwed"),
  },
]
