const end = "gateway-turn-end"

const without = (guard) => (spec) => spec.replace(`${guard} == TRUE`, `${guard} == FALSE`)

export const probes = [
  {
    document: end,
    name: "Call a turn that a restart cut off ended",
    expectedRules: ["EndedForGood"],
    mutate: without("WaitsForOwed"),
  },
  {
    document: end,
    name: "Call a turn that hit the usage limit ended",
    expectedRules: ["EndedForGood"],
    mutate: without("AsksForContinuation"),
  },
  {
    document: end,
    name: "Read the continuation before it was planned",
    expectedRules: ["EndedForGood"],
    mutate: without("PlansFirst"),
  },
  {
    document: end,
    name: "Overlook a continuation that is just being sent",
    expectedRules: ["EndedForGood"],
    mutate: without("WaitsWhileSent"),
  },
  {
    document: end,
    name: "Stop at the first turn when the message went on in another",
    expectedRules: ["EndedForGood"],
    mutate: without("GoesOnWithIt"),
  },
]
