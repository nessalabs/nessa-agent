const document = "sdk-turn-stop"

export const probes = [
  {
    document,
    name: "Look only once, before the queue",
    expectedRules: ["EndedMeansEnded"],
    mutate: (spec) =>
      spec.replace(
        `ELSE step' = "LookAgain" /\\ UNCHANGED <<place, how, answer>>`,
        `ELSE Answer("Ended") /\\ UNCHANGED <<place, how>>`,
      ),
  },
  {
    document,
    name: "Give a stopped turn to the agent",
    expectedRules: ["StoppedBeforeMeansNeverGiven"],
    mutate: (spec) =>
      spec.replace(
        `place = "Selected" /\\ mark = "None" /\\ place'`,
        `place = "Selected" /\\ place'`,
      ),
  },
  {
    document,
    name: "Say a turn that a close cuts was stopped",
    expectedRules: ["OkIsNeverOwed", "OkReachesTheTurn"],
    mutate: (spec) =>
      spec.replace(
        `Answer("Closed") /\\ UNCHANGED <<mark, asked>>`,
        `Answer("Ok") /\\ UNCHANGED <<mark, asked>>`,
      ),
  },
  {
    document,
    name: "Let a close forget that the agent was asked",
    expectedRules: ["OkIsNeverOwed"],
    mutate: (spec) =>
      spec.replace(`mark' = IF asked THEN "Stop" ELSE "Close"`, `mark' = "Close"`),
  },
  {
    document,
    name: "Say the turn stops when the agent cannot stop one",
    expectedRules: ["OkReachesTheTurn", "StoppedBeforeMeansNeverGiven"],
    mutate: (spec) => spec.replace(`Answer("Unsupported")`, `Answer("Ok")`),
  },
  {
    document,
    name: "Ask an agent that cannot stop one turn",
    expectedRules: ["RefusedTouchesNothing"],
    mutate: (spec) =>
      spec.replace(
        `Answer("Unsupported") /\\ UNCHANGED <<mark, asked>>`,
        `Answer("Unsupported") /\\ asked' = TRUE /\\ UNCHANGED mark`,
      ),
  },
  {
    document,
    name: "Say a turn is closing when a stop came first",
    expectedRules: ["ClosedMeansClosing"],
    mutate: (spec) =>
      spec.replace(
        `            mark' = "Stop" /\\ Answer("Ok") /\\ UNCHANGED asked`,
        `            Answer("Closed") /\\ UNCHANGED <<mark, asked>>`,
      ),
  },
  {
    document,
    name: "End a prepared turn as stopped when nobody stopped it",
    expectedRules: ["OnlyAStopStops"],
    mutate: (spec) =>
      spec.replace(
        `place = "Selected" /\\ mark = "Stop" /\\ End`,
        `place = "Selected" /\\ End`,
      ),
  },
  {
    document,
    name: "Let a turn whose agent died after the stop run again",
    expectedRules: ["OkIsNeverOwed"],
    mutate: (spec) =>
      spec.replace(`Settle(IF asked THEN "Stopped" ELSE "Failed")`, `Settle("Failed")`),
  },
  {
    document,
    name: "Keep a stop that the agent refused",
    expectedRules: ["RefusedTouchesNothing"],
    mutate: (spec) => spec.replace(`/\\ asked' = FALSE /\\`, `/\\ UNCHANGED asked /\\`),
  },
]
