const document = "sdk-cleanup-proof"

export const probes = [
  {
    document,
    name: "The proof does not know its close's own retirement",
    expectedRules: ["StaleOnlyWhenSuperseded"],
    mutate: (spec) =>
      spec.replace(
        "/\\ (attGen = ticket[1] \\/ attGen = ownRetired)",
        "/\\ attGen = ticket[1]",
      ),
  },
  {
    document,
    name: "Any recorded retirement is taken as current, however much moved since",
    expectedRules: ["RecordedOnlyWhenCurrent"],
    mutate: (spec) =>
      spec.replace(
        "/\\ (attGen = ticket[1] \\/ attGen = ownRetired)",
        "/\\ (attGen = ticket[1] \\/ ownRetired # None)",
      ),
  },
  {
    document,
    name: "Fence the proof on the provider generation alone",
    expectedRules: ["RecordedOnlyWhenCurrent"],
    mutate: (spec) =>
      spec.replace("/\\ (attGen = ticket[1] \\/ attGen = ownRetired)", "/\\ TRUE"),
  },
  {
    document,
    name: "Fence the proof on the attachment generation alone",
    expectedRules: ["RecordedOnlyWhenCurrent"],
    mutate: (spec) =>
      spec.replace("Current == /\\ provGen = ticket[2]", "Current == /\\ TRUE"),
  },
]
