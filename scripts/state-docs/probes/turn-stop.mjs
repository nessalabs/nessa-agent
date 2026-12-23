const document = "sdk-turn-stop"

export const probes = [
  {
    document,
    name: "Look only once, before the queue",
    expectedRules: ["EndedMeansEnded"],
    mutate: (spec) =>
      spec.replace(
        `ELSE Go(c, "LookAgain") /\\ UNCHANGED <<place, how>>`,
        `ELSE Answer(c, "Ended") /\\ UNCHANGED <<place, how>>`,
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
        `Answer(c, "Closed") /\\ UNCHANGED <<mark, asks>>`,
        `Answer(c, "Ok") /\\ UNCHANGED <<mark, asks>>`,
      ),
  },
  {
    document,
    name: "Let a close forget that the agent was asked",
    expectedRules: ["OkIsNeverOwed"],
    mutate: (spec) =>
      spec.replace(`mark' = IF asks # {} THEN "Stop" ELSE "Close"`, `mark' = "Close"`),
  },
  {
    document,
    name: "Say the turn stops when the agent cannot stop one",
    expectedRules: ["OkReachesTheTurn", "StoppedBeforeMeansNeverGiven"],
    mutate: (spec) => spec.replace(`Answer(c, "Unsupported")`, `Answer(c, "Ok")`),
  },
  {
    document,
    name: "Ask an agent that cannot stop one turn",
    expectedRules: ["RefusedTouchesNothing"],
    mutate: (spec) =>
      spec.replace(
        `Answer(c, "Unsupported") /\\ UNCHANGED <<mark, asks>>`,
        `Answer(c, "Unsupported") /\\ asks' = {c} /\\ UNCHANGED mark`,
      ),
  },
  {
    document,
    name: "Say a turn is closing when a stop came first",
    expectedRules: ["ClosedMeansClosing"],
    mutate: (spec) =>
      spec.replace(
        `            mark' = "Stop" /\\ Answer(c, "Ok") /\\ UNCHANGED asks`,
        `            Answer(c, "Closed") /\\ UNCHANGED <<mark, asks>>`,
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
      spec.replace(
        `Settle(IF asks # {} \\/ mark = "Stop" THEN "Stopped" ELSE "Failed")`,
        `Settle("Failed")`,
      ),
  },
  {
    document,
    name: "Keep a stop that the agent refused",
    expectedRules: ["RefusedTouchesNothing"],
    mutate: (spec) =>
      spec.replace(`/\\ asks' = asks \\ {c} /\\`, `/\\ UNCHANGED asks /\\`),
  },
  {
    document,
    name: "Let a refusal take back the stop of another call",
    expectedRules: ["OkIsNeverOwed", "OkReachesTheTurn"],
    mutate: (spec) => spec.replace(`asks' = asks \\ {c} /\\`, `asks' = {} /\\`),
  },
  {
    document,
    name: "Forget the stop that a close kept when the agent refuses it",
    expectedRules: ["OkIsNeverOwed"],
    mutate: (spec) => spec.replace(`asks # {} \\/ mark = "Stop" THEN`, `asks # {} THEN`),
  },
]
