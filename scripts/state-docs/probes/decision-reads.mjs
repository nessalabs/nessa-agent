const document = "desktop-workspace-decision-reads"

export const probes = [
  {
    document,
    name: "Let only the newest read show its answer",
    expectedRules: ["ShowsNewestAnswered"],
    mutate: (spec) => spec.replace("  /\\ IF r > shown", "  /\\ IF r = asked"),
  },
  {
    document,
    name: "Mark the state failed when an older read fails",
    expectedRules: ["StateIsNewestAsked"],
    mutate: (spec) =>
      spec.replace(
        '/\\ state\' = IF r = asked THEN "failed" ELSE state',
        '/\\ state\' = "failed"',
      ),
  },
  {
    document,
    name: "Give an overtaken caller nothing",
    expectedRules: ["CallerGetsOwnAnswer"],
    mutate: (spec) =>
      spec.replace(
        '/\\ returned\' = [returned EXCEPT ![r] = "list"]',
        '/\\ returned\' = [returned EXCEPT ![r] = IF r = asked THEN "list" ELSE "nothing"]',
      ),
  },
]
