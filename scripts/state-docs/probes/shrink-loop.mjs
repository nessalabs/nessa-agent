function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique shrink-loop text was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

export const probes = [
  {
    document: "tooling-shrink-loop",
    name: "A candidate is kept without reproducing the failure",
    expectedRules: ["BestFails"],
    mutate: (spec) => replaceExactlyOnce(spec, "  /\\ needed \\subseteq cand\n", ""),
  },
  {
    document: "tooling-shrink-loop",
    name: "A candidate is dropped after its first miss",
    expectedRules: ["RejectsAfterEveryTry"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "IF tries + 1 = Tries",
        "IF tries + 1 = Tries \\/ cand = {}",
      ),
  },
  {
    document: "tooling-shrink-loop",
    name: "Reruns go on past the budget",
    expectedRules: ["WithinBudget"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "Missed ==\n  /\\ candOn\n  /\\ tries < Tries\n  /\\ spent < Budget\n",
        "Missed ==\n  /\\ candOn\n  /\\ tries < Tries\n",
      ),
  },
  {
    document: "tooling-shrink-loop",
    name: "The story file is written from the original trace",
    expectedRules: ["WrittenIsBest"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "  /\\ phase' = \"done\"\n  /\\ written' = best\n",
        "  /\\ phase' = \"done\"\n  /\\ written' = Steps\n",
      ),
  },
  {
    document: "tooling-shrink-loop",
    name: "Shrinking stops with budget left before every single step was tried",
    expectedRules: ["DoneIsLocalMinimum"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "  /\\ (spent = Budget \\/ (confirmed /\\ Settled))\n",
        "",
      ),
  },
  {
    document: "tooling-shrink-loop",
    name: "An abort writes the original trace instead of the best one",
    expectedRules: ["WrittenIsBest"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "  /\\ aborted' = TRUE\n  /\\ candOn' = FALSE\n  /\\ tries' = 0\n  /\\ written' = best\n",
        "  /\\ aborted' = TRUE\n  /\\ candOn' = FALSE\n  /\\ tries' = 0\n  /\\ written' = Steps\n",
      ),
  },
  {
    document: "tooling-shrink-loop",
    name: "An abort writes a story though the replay never broke the invariant",
    expectedRules: ["StoryOnlyWhenReproduced"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "  /\\ wrote' = confirmed\n  /\\ UNCHANGED <<needed, replayable, confirmed, best, cand, spent,",
        "  /\\ wrote' = TRUE\n  /\\ UNCHANGED <<needed, replayable, confirmed, best, cand, spent,",
      ),
  },
]
