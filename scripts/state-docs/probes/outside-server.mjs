const document = "sdk-outside-server"

const swap = (from, to) => (spec) => {
  const changed = spec.replace(from, () => to)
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
      `/\\ server = "Serving" /\\ (IF held = 0 THEN TRUE ELSE agents[held] = "Broken")\n  /\\ \\E n \\in Fresh`,
    ),
  },
  {
    document,
    name: "Open a session again while a request still uses its old agent",
    expectedRules: ["SessionIsFree"],
    mutate: swap(`LetsGo /\\ held \\notin using /\\`, `LetsGo /\\`),
  },
  {
    document,
    name: "Keep an agent in use until the request that uses it has the lock",
    expectedRules: ["LettingGoCanFinish"],
    mutate: (spec) =>
      swap(
        `LettingGoFinishes == LetsGo ~> held = 0`,
        `LettingGoFinishes == []TRUE`,
      )(
        swap(
          `  /\\ \\E n \\in using : using'`,
          `  /\\ ~LetsGo /\\ \\E n \\in using : using'`,
        )(spec),
      ),
  },
  {
    document,
    name: "Let go of a broken agent whose close failed",
    expectedRules: ["NoneIsForgotten"],
    mutate: (spec) =>
      swap(
        `Report ==\n`,
        `Forgets ==\n  /\\ held # 0 /\\ agents[held] = "Broken" /\\ held' = 0\n  /\\ UNCHANGED <<server, agents, using, seen, store, told, wronged>>\nReport ==\n`,
      )(swap(`  \\/ OpenAgent`, `  \\/ Forgets \\/ OpenAgent`)(spec)),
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
