const document = "sdk-turn-progress"

export const probes = [
  {
    document,
    name: "Show the last start time after the turn finished",
    expectedRules: ["SinceIffRunning"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ sSince' = IF phase = "Running" THEN since ELSE 0`,
        `  /\\ sSince' = since`,
      ),
  },
  {
    document,
    name: "Dispatch without stamping the start",
    expectedRules: ["SinceIffRunning"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ phase' = "Running" /\\ since' = turn`,
        `  /\\ phase' = "Running" /\\ since' = 0`,
      ),
  },
  {
    document,
    name: "Stamp the start once and keep it for later turns",
    expectedRules: ["SinceIsThisTurn"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ phase' = "Running" /\\ since' = turn`,
        `  /\\ phase' = "Running" /\\ since' = IF since = 0 THEN turn ELSE since`,
      ),
  },
  {
    document,
    name: "Keep the last turn's plan when a new turn is admitted",
    expectedRules: ["HeldPlanIsCurrent"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ turn' = turn + 1 /\\ phase' = "Queued" /\\ planTurn' = 0\n  /\\ UNCHANGED <<since, inFlight, waiting>>`,
        `  /\\ turn' = turn + 1 /\\ phase' = "Queued"\n  /\\ UNCHANGED <<since, inFlight, waiting, planTurn>>`,
      ),
  },
  {
    document,
    name: "Apply a plan that arrives late from an older turn",
    expectedRules: ["HeldPlanIsCurrent"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ planTurn' = IF k = turn /\\ phase = "Running" THEN k ELSE planTurn`,
        `  /\\ planTurn' = k`,
      ),
  },
  {
    document,
    name: "Describe the turn queued behind while the running turn still runs",
    expectedRules: ["SinceIsThisTurn"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ waiting' = turn + 1\n  /\\ UNCHANGED <<turn, phase, since, planTurn, inFlight>>`,
        `  /\\ waiting' = turn + 1 /\\ turn' = turn + 1\n  /\\ UNCHANGED <<phase, since, planTurn, inFlight>>`,
      ),
  },
  {
    document,
    name: "Start the turn queued behind with the finished turn's plan",
    expectedRules: ["HeldPlanIsCurrent"],
    mutate: (spec) =>
      spec.replace(
        `THEN /\\ turn' = waiting /\\ phase' = "Queued" /\\ planTurn' = 0 /\\ waiting' = 0`,
        `THEN /\\ turn' = waiting /\\ phase' = "Queued" /\\ waiting' = 0 /\\ UNCHANGED planTurn`,
      ),
  },
]
