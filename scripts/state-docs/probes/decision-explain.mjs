const page = "gateway-decision-explain"

export const probes = [
  {
    document: page,
    name: "Let a person other than the settler attach a reason",
    expectedRules: ["OnlySettlerExplains"],
    mutate: (spec) => spec.replace("  /\\ p = settledBy\n", "  /\\ TRUE\n"),
  },
  {
    document: page,
    name: "Accept an explanation after the 10-minute window has passed",
    expectedRules: ["OnlyWithinExplainWindow"],
    mutate: (spec) =>
      spec.replace("  /\\ now - settledAt <= ExplainWindow\n", "  /\\ TRUE\n"),
  },
  {
    document: page,
    name: "Allow explaining an ask while pending or after a bind was taken back",
    expectedRules: ["NeverExplainUnsettledOrTakenBack"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ state = "confirmed"\n  /\\ p = settledBy\n',
        '  /\\ state \\in {"waiting", "pending", "confirmed"}\n  /\\ (state = "confirmed" => p = settledBy)\n',
      ),
  },
  {
    document: page,
    name: "Keep the earlier reason when a second explanation arrives within the window",
    expectedRules: ["LatestExplainWins"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ reason' = r\n",
        "  /\\ reason' = IF reason = None THEN r ELSE reason\n",
      ),
  },
]
