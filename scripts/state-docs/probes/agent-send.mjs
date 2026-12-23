const document = "sdk-agent-send"

export const probes = [
  {
    document,
    name: "Queue a steered message the agent never answered",
    expectedRules: ["GivenOnce"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ Offered /\\ effects' \\in {effects, effects + 1} /\\ place' = "Ended"`,
        `  /\\ Offered /\\ effects' \\in {effects, effects + 1} /\\ place' = "Queued"`,
      ),
  },
  {
    document,
    name: "Say nothing happened when the agent never answered",
    expectedRules: ["NoMeansNever"],
    mutate: (spec) =>
      spec.replace(
        `/\\ place' = "Ended"\n  /\\ call' = Answered("Unknown")`,
        `/\\ place' = "Ended"\n  /\\ call' = Answered("No")`,
      ),
  },
  {
    document,
    name: "Say nothing happened when the save never answered",
    expectedRules: ["NoMeansNever"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ Arriving /\\ call' = Answered("Unknown")`,
        `  /\\ Arriving /\\ call' = Answered("No")`,
      ),
  },
  {
    document,
    name: "Offer a steered message again after a restart",
    expectedRules: ["GivenOnce"],
    mutate: (spec) =>
      spec.replace(
        `place = "Offering" /\\ place' = "Ended" /\\ effects'`,
        `place = "Offering" /\\ place' = "Owed" /\\ effects'`,
      ),
  },
  {
    document,
    name: "Say the message was taken when its save never answered",
    expectedRules: ["OkMeansKept"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ Arriving /\\ call' = Answered("Unknown")`,
        `  /\\ Arriving /\\ call' = Answered("Ok")`,
      ),
  },
  {
    document,
    name: "Give the words to the agent before they are saved",
    expectedRules: ["TakenIsSaved"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ Arriving /\\ record' = "Saved" /\\ place' = First`,
        `  /\\ Arriving /\\ record' = "No" /\\ place' = First`,
      ),
  },
  {
    document,
    name: "Say nothing happened for a message a restart close left owed",
    expectedRules: ["NoMeansNever"],
    mutate: (spec) =>
      spec.replace(`ELSE IF owed THEN "Unknown" ELSE "No"`, `ELSE "No"`),
  },
  {
    document,
    name: "Say nothing happened when the id is taken by another sender",
    expectedRules: ["NoMeansNever"],
    mutate: (spec) =>
      spec.replace(
        `record = "Saved" /\\ call' = "Unknown"`,
        `record = "Saved" /\\ call' = "No"`,
      ),
  },
]
