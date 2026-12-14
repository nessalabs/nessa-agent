const working = "desktop-workspace-artifact-thread-working"

export const probes = [
  {
    document: working,
    name: "Let any turn's end mark the newest ask the desktop knows as ended",
    expectedRules: ["KnowsOnlyTruth"],
    mutate: (spec) =>
      spec.replace(
        "ELSE ended' = ended \\cup {e.i} /\\ UNCHANGED known",
        "ELSE ended' = ended \\cup {e.i} \\cup (IF known = {} THEN {} ELSE {CHOOSE x \\in known : \\A y \\in known : y <= x}) /\\ UNCHANGED known",
      ),
  },
  {
    document: working,
    name: "Learn of an ask from the event that its turn ended",
    expectedRules: ["KnowsOnlyTruth"],
    mutate: (spec) =>
      spec.replace(
        "/\\ IF e.k = \"ask\" THEN known' = known \\cup {e.i} /\\ UNCHANGED ended",
        "/\\ IF e.k = \"ask\" THEN known' = known \\cup {e.i, e.i + 1} /\\ UNCHANGED ended",
      ),
  },
  {
    document: working,
    name: "Show working only for the newest ask the desktop knows",
    expectedRules: ["CaughtUpShowsTruth"],
    mutate: (spec) =>
      spec.replace(
        "Shown == \\E i \\in known : i \\notin ended",
        "Shown == known # {} /\\ (CHOOSE x \\in known : \\A y \\in known : y <= x) \\notin ended",
      ),
  },
]
