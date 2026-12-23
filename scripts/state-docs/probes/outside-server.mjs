const document = "sdk-outside-server"

const swap = (from, to) => (spec) => {
  const changed = spec.replace(from, to)
  if (changed === spec) throw new Error(`The model has no ${from}`)
  return changed
}

export const probes = [
  {
    document,
    name: "Open an agent beside one that could not be ended",
    expectedRules: ["OneAgent"],
    mutate: swap(
      `/\\ server = "Serving" /\\ held = 0\n  /\\ \\E n \\in Fresh`,
      `/\\ server = "Serving"\n  /\\ \\E n \\in Fresh`,
    ),
  },
  {
    document,
    name: "Let go of a broken agent whose close failed",
    expectedRules: ["NoneIsForgotten"],
    mutate: swap(
      `                  \\/ UNCHANGED <<held, agents>>\n          ELSE`,
      `                  \\/ held' = 0 /\\ UNCHANGED agents\n          ELSE`,
    ),
  },
  {
    document,
    name: "Close whichever agent the session has when an older one is reported",
    expectedRules: ["OnlyBrokenIsReported"],
    mutate: swap(`SameAgent(n) == held = n`, `SameAgent(n) == TRUE`),
  },
  {
    document,
    name: "Shut the records down before the agents are closed",
    expectedRules: ["StoreOutlivesAgents"],
    mutate: swap(
      `/\\ server = "Stopping" /\\ held = 0 /\\ store = "Open"`,
      `/\\ server = "Stopping" /\\ store = "Open"`,
    ),
  },
  {
    document,
    name: "Go on opening agents while the server stops",
    expectedRules: ["StoreOutlivesAgents"],
    mutate: swap(
      `  /\\ server = "Serving" /\\ held = 0\n  /\\ \\E n \\in Fresh`,
      `  /\\ server # "Stopped" /\\ held = 0\n  /\\ \\E n \\in Fresh`,
    ),
  },
  {
    document,
    name: "Wait for an agent that will not close before the server stops",
    expectedRules: ["StopCanFinish"],
    mutate: (spec) =>
      swap(
        `StopFinishes == (server = "Stopping") ~> (server = "Stopped")`,
        `StopFinishes == []TRUE`,
      )(
        swap(
          `/\\ server = "Stopping" /\\ held # 0 /\\ held' = 0`,
          `/\\ server = "Stopping" /\\ held # 0 /\\ agents[held] = "Up" /\\ held' = 0`,
        )(spec),
      ),
  },
]
