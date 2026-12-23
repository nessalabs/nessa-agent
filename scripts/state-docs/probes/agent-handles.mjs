const document = "sdk-agent-handles"

const withoutPromise = (spec, name, promise) => {
  const changed = spec.replace(`${name} == ${promise}`, `${name} == []TRUE`)
  if (changed === spec) throw new Error(`The model has no ${name} promise to set aside`)
  return changed
}

export const probes = [
  {
    document,
    name: "Take a new turn while a waiting close is finishing the old ones",
    expectedRules: ["DrainingTakesNothingNew"],
    mutate: (spec) => spec.replace(`MaySend == life = "Open"`, `MaySend == Working`),
  },
  {
    document,
    name: "Take a new turn after the agent closed",
    expectedRules: ["ClosedHoldsNoWork"],
    mutate: (spec) =>
      spec.replace(`MaySend == life = "Open"`, `MaySend == life \\in {"Open", "Closed"}`),
  },
  {
    document,
    name: "Close when idle without waiting for the turns already taken",
    expectedRules: ["ClosedHoldsNoWork"],
    mutate: (spec) =>
      spec.replace(`life = "Draining" /\\ Unsettled = {} /\\`, `life = "Draining" /\\`),
  },
  {
    document,
    name: "Cut the taken turns when a waiting close runs out of patience",
    expectedRules: ["OnlyAnAskedCloseCuts"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ life = "Draining" /\\ Unsettled = {} /\\ life' = "Closing" /\\ why' = "Idle"\n  /\\ UNCHANGED <<proc, saved, turn, kept, idle, cut>>`,
        `  /\\ life = "Draining" /\\ life' = "Closing" /\\ why' = "Idle"\n  /\\ turn' = [t \\in T |-> IF t \\in Unsettled THEN why' ELSE turn[t]]\n  /\\ UNCHANGED <<proc, saved, kept, idle, cut>>`,
      ),
  },
  {
    document,
    name: "Let a later close rename the cause of the turns already cut",
    expectedRules: ["FirstCauseStays"],
    mutate: (spec) =>
      spec
        .replace(
          `  /\\ life = "Closing" /\\ (proc # "Down" \\/ saved = "Pending")\n  /\\ life' = "Stuck"`,
          `  /\\ life = "Closing" /\\ (proc # "Down" \\/ saved = "Pending")\n  /\\ life' = "Stuck" /\\ why' = "Trouble"`,
        )
        .replace(
          `/\\ cut' = Told(cut, "Kept")\n  /\\ UNCHANGED <<why, proc,`,
          `/\\ cut' = Told(cut, "Kept")\n  /\\ UNCHANGED <<proc,`,
        ),
  },
  {
    document,
    name: "Say released while the agent program still runs",
    expectedRules: ["ReleasedIsTrue"],
    mutate: (spec) =>
      spec.replace(
        `life = "Closing" /\\ proc = "Down" /\\ saved = "Yes"`,
        `life = "Closing" /\\ saved = "Yes"`,
      ),
  },
  {
    document,
    name: "Say released before the close was recorded",
    expectedRules: ["ReleasedIsTrue"],
    mutate: (spec) =>
      spec.replace(
        `life = "Closing" /\\ proc = "Down" /\\ saved = "Yes"`,
        `life = "Closing" /\\ proc = "Down"`,
      ),
  },
  {
    document,
    name: "Say released when cleanup failed",
    expectedRules: ["ReleasedIsTrue"],
    mutate: (spec) =>
      spec.replace(`idle' = Told(idle, "Kept")`, `idle' = Told(idle, "Released")`),
  },
  {
    document,
    name: "Stop answering reviews once a waiting close began",
    expectedRules: ["CloseCanFinish"],
    mutate: (spec) =>
      withoutPromise(
        spec.replace(`MayAnswer == Working`, `MayAnswer == life = "Open"`),
        "IdleCloseAnswers",
        `(idle = "Waiting") ~> (idle # "Waiting")`,
      ),
  },
  {
    document,
    name: "Leave a close waiting when its cleanup fails",
    expectedRules: ["CloseCanFinish"],
    mutate: (spec) =>
      withoutPromise(
        spec.replace(`cut' = Told(cut, "Kept")`, `cut' = cut`),
        "CutCloseAnswers",
        `(cut = "Waiting") ~> (cut # "Waiting")`,
      ),
  },
  {
    document,
    name: "Close when idle while a taken message is still being saved",
    expectedRules: ["ClosedHoldsNoWork"],
    mutate: (spec) =>
      spec.replace(
        `life = "Draining" /\\ Unsettled = {} /\\`,
        `life = "Draining" /\\ (\\A t \\in Unsettled : turn[t] = "Saving") /\\`,
      ),
  },
]
