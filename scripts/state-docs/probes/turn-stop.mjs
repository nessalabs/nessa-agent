const document = "sdk-turn-stop"

export const probes = [
  {
    document,
    name: "Lose sight of a turn between the queue and the agent",
    expectedRules: ["NotRunningMeansEnded"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ IF place = "Selected"\n     THEN marked' = TRUE`,
        `  /\\ IF FALSE\n     THEN marked' = TRUE`,
      ),
  },
  {
    document,
    name: "Give a stopped turn to the agent",
    expectedRules: ["OkReachesTheTurn", "StoppedBeforeMeansNeverGiven"],
    mutate: (spec) =>
      spec.replace(
        `place = "Selected" /\\ ~marked /\\ place'`,
        `place = "Selected" /\\ place'`,
      ),
  },
  {
    document,
    name: "Say the turn stops when the agent cannot stop one",
    expectedRules: ["OkReachesTheTurn", "StoppedBeforeMeansNeverGiven"],
    mutate: (spec) => spec.replace(`IF can THEN "Ok" ELSE "Unsupported"`, `"Ok"`),
  },
  {
    document,
    name: "Ask an agent that cannot stop one turn",
    expectedRules: ["UnsupportedTouchesNothing"],
    mutate: (spec) => spec.replace(`/\\ asked' = can`, `/\\ asked' = TRUE`),
  },
  {
    document,
    name: "End a prepared turn as stopped when nobody stopped it",
    expectedRules: ["OnlyAStopStops"],
    mutate: (spec) =>
      spec.replace(`place = "Selected" /\\ marked /\\ End`, `place = "Selected" /\\ End`),
  },
]
