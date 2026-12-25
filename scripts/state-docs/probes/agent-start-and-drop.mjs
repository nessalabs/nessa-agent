const document = "sdk-agent-start-and-drop"

const withoutPromise = (spec, name, promise) => {
  const changed = spec.replace(`${name} == ${promise}`, `${name} == []TRUE`)
  if (changed === spec) throw new Error(`The model has no ${name} promise to set aside`)
  return changed
}

export const probes = [
  {
    document,
    name: "Answer start before the agent program runs",
    expectedRules: ["OkMeansUsable"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ life = "Starting" /\\ proc = "Up" /\\ life' = "Open"`,
        `  /\\ life = "Starting" /\\ life' = "Open"`,
      ),
  },
  {
    document,
    name: "Answer that start failed and forget the program it started",
    expectedRules: ["FailedStartSaysWhatIsLeft"],
    mutate: (spec) =>
      spec
        .replace(
          `  /\\ life = "Starting" /\\ life' = "Closing"\n  /\\ turn' = (IF turn \\in Live THEN "Ended" ELSE turn)\n  /\\ UNCHANGED <<start, proc, held, saved>>`,
          `  /\\ life = "Starting" /\\ life' = "Closed" /\\ start' = Told0 /\\ UNCHANGED <<proc, turn, held, saved>>`,
        )
        .replace(`Ready ==\n`, `Told0 == IF held THEN "Failed" ELSE "Gone"\nReady ==\n`),
  },
  {
    document,
    name: "Close without waiting for the program to be released",
    expectedRules: ["ClosedLeavesNothing"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ life = "Closing" /\\ proc # "Up" /\\ saved /\\ life' = "Closed"`,
        `  /\\ life = "Closing" /\\ saved /\\ life' = "Closed"`,
      ),
  },
  {
    document,
    name: "Close as soon as the last handle is dropped, work or not",
    expectedRules: ["WorkKeepsTheAgent"],
    mutate: (spec) =>
      spec.replace(
        `~held /\\ life = "Open" /\\ turn \\notin Live /\\`,
        `~held /\\ life = "Open" /\\`,
      ),
  },
  {
    document,
    name: "Cut the running turn when the last handle is dropped",
    expectedRules: ["LeavingCutsNothing"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ held /\\ held' = FALSE /\\ start' = (IF start = "Failed" THEN "Gone" ELSE start)\n  /\\ UNCHANGED <<life, proc, turn, saved>>`,
        `  /\\ held /\\ held' = FALSE /\\ start' = (IF start = "Failed" THEN "Gone" ELSE start)\n  /\\ turn' = (IF turn \\in Live THEN "Cut" ELSE turn)\n  /\\ UNCHANGED <<life, proc, saved>>`,
      ),
  },
  {
    document,
    name: "Never answer start when its cleanup fails",
    expectedRules: ["StartCanAnswer"],
    mutate: (spec) =>
      withoutPromise(
        spec.replace(
          `life' = "Stuck" /\\ start' = Told`,
          `life' = "Stuck" /\\ start' = start`,
        ),
        "StartAnswers",
        `(start = "Waiting") ~> (start # "Waiting")`,
      ),
  },
  {
    document,
    name: "Leave a review waiting for a person when nobody can answer it",
    expectedRules: ["LeftAgentCanGo"],
    mutate: (spec) =>
      withoutPromise(
        spec.replace(
          `  /\\ ~held /\\ turn = "Review" /\\ turn' = "Running"`,
          `  /\\ FALSE /\\ turn = "Review" /\\ turn' = "Running"`,
        ),
        "LeftAgentGoes",
        `(~held) ~> (life \\in {"Closed", "Stuck"})`,
      ),
  },
  {
    document,
    name: "Answer that start failed without a way to release what is left",
    expectedRules: ["FailedStartCanBeEnded"],
    mutate: (spec) =>
      spec.replace(`FailureKeepsAgent == held`, `FailureKeepsAgent == FALSE`),
  },
  {
    document,
    name: "Forget an opened agent that was left before it started",
    expectedRules: ["LeftAgentCanGo"],
    mutate: (spec) =>
      withoutPromise(
        spec.replace(
          `/\\ ~held /\\ life = "Opened" /\\`,
          `/\\ FALSE /\\ life = "Opened" /\\`,
        ),
        "LeftAgentGoes",
        `(~held) ~> (life \\in {"Closed", "Stuck"})`,
      ),
  },
]
