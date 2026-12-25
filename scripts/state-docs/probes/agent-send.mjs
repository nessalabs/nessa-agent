const document = "sdk-agent-send"

export const probes = [
  {
    document,
    name: "Queue a steered message the agent never answered",
    expectedRules: ["GivenOnce"],
    mutate: (spec) =>
      spec
        .replace(
          `/\\ Offered /\\ had' \\in BOOLEAN /\\ place' = "Ended"`,
          `/\\ Offered /\\ had' = FALSE /\\ place' = "Queued"`,
        )
        .replace(
          `  /\\ effects' = IF had' THEN effects + 1 ELSE effects\n  /\\ call' = Answered("Unknown")`,
          `  /\\ effects' = effects + 1\n  /\\ call' = Answered("Unknown")`,
        ),
  },
  {
    document,
    name: "Say nothing happened when the agent never answered",
    expectedRules: ["NoMeansNever"],
    mutate: (spec) =>
      spec.replace(
        `/\\ call' = Answered("Unknown") /\\ UNCHANGED <<record, fresh, down>>`,
        `/\\ call' = Answered("No") /\\ UNCHANGED <<record, fresh, down>>`,
      ),
  },
  {
    document,
    name: "Say nothing happened when the save never answered",
    expectedRules: ["NoMeansNever"],
    mutate: (spec) =>
      spec.replace(
        `/\\ Arriving /\\ call' = Answered("Unknown")`,
        `/\\ Arriving /\\ call' = Answered("No")`,
      ),
  },
  {
    document,
    name: "Forget after a restart that a steered message was offered",
    expectedRules: ["GivenOnce"],
    mutate: (spec) =>
      spec.replace(
        `place = "Offering" /\\ place' = "Ended" /\\ had' \\in BOOLEAN\n        /\\ effects' = IF had' THEN effects + 1 ELSE effects`,
        `place = "Offering" /\\ place' = "Owed" /\\ had' = FALSE\n        /\\ effects' \\in {effects, effects + 1}`,
      ),
  },
  {
    document,
    name: "Say the message was taken when its save never answered",
    expectedRules: ["OkMeansKept"],
    mutate: (spec) =>
      spec.replace(
        `/\\ Arriving /\\ call' = Answered("Unknown")`,
        `/\\ Arriving /\\ call' = Answered("Ok")`,
      ),
  },
  {
    document,
    name: "Give the words to the agent before they are saved",
    expectedRules: ["TakenIsSaved"],
    mutate: (spec) =>
      spec.replace(
        `/\\ Arriving /\\ record' = "Saved" /\\ place' = First`,
        `/\\ Arriving /\\ record' = "No" /\\ place' = First`,
      ),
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
  {
    document,
    name: "Say nothing happened for a message that is still owed",
    expectedRules: ["NoMeansNever"],
    mutate: (spec) =>
      spec.replace(
        `IF ~given /\\ ~owed /\\ kept THEN "No"`,
        `IF ~given /\\ kept THEN "No"`,
      ),
  },
  {
    document,
    name: "Say nothing happened when the ending was not saved",
    expectedRules: ["NoMeansNever"],
    mutate: (spec) =>
      spec.replace(
        `IF ~given /\\ ~owed /\\ kept THEN "No"`,
        `IF ~given /\\ ~owed THEN "No"`,
      ),
  },
  {
    document,
    name: "Judge only the last turn of a message that was resumed",
    expectedRules: ["NoMeansNever"],
    mutate: (spec) =>
      spec.replace(
        `IF ~given /\\ ~owed /\\ kept THEN "No"`,
        `IF ~owed /\\ kept THEN "No"`,
      ),
  },
  {
    document,
    name: "Say nothing happened when only the ending was saved",
    expectedRules: ["NoMeansNever"],
    mutate: (spec) =>
      spec.replace(
        "EverySaved(ending, result) == ending /\\ result",
        "EverySaved(ending, result) == ending",
      ),
  },
]
