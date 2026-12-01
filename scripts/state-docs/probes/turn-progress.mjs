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
      spec.replace(`  /\\ phase' = "Running" /\\ since' = turn`, `  /\\ phase' = "Running" /\\ since' = 0`),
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
        `  /\\ turn' = turn + 1 /\\ phase' = "Queued" /\\ planTurn' = 0\n  /\\ UNCHANGED <<since, inFlight>>`,
        `  /\\ turn' = turn + 1 /\\ phase' = "Queued"\n  /\\ UNCHANGED <<since, inFlight, planTurn>>`,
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
]
