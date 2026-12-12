const document = "sdk-agent-start-stderr"

export const probes = [
  {
    document,
    name: "Keep the stderr tail after initialize answers",
    expectedRules: ["NothingKeptAfterAnswer"],
    mutate: (spec) => spec.replace("DropOnAnswer == TRUE", "DropOnAnswer == FALSE"),
  },
  {
    document,
    name: "Log a tail while the start is still open",
    expectedRules: ["LogOnlyAfterFailure"],
    mutate: (spec) => spec.replace("  /\\ logged = NoLog", "  /\\ logged = 0"),
  },
  {
    document,
    name: "Log an empty tail after stderr was read",
    expectedRules: ["LogHasEverythingWritten"],
    mutate: (spec) => spec.replace("  /\\ logged' = tail", "  /\\ logged' = 0"),
  },
  {
    document,
    name: "Stop reading stderr once initialize has answered",
    expectedRules: ["DrainNeverStops"],
    mutate: (spec) =>
      spec.replace("DrainAfterAnswer == TRUE", "DrainAfterAnswer == FALSE"),
  },
]
