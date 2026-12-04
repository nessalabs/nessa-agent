function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique shared-with-you action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const document = "desktop-workspace-shared-with-you"

export const probes = [
  {
    document,
    name: "The gateway admits a step by what the sharee's window offered",
    expectedRules: ["ActedWithinShare"],
    mutate: (spec) =>
      replaceExactlyOnce(spec, "IF Rank(role) >= need", "IF Rank(offered) >= need"),
  },
  {
    document,
    name: "The view takes an answer whatever its sequence",
    expectedRules: ["OfferedIsNewest"],
    mutate: (spec) => replaceExactlyOnce(spec, "IF a.seq > shownSeq", "IF TRUE"),
  },
  {
    document,
    name: "A refused step ends the view without reading again",
    expectedRules: ["EndedOnlyWhenGone"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "ELSE UNCHANGED <<acted, ended>>",
        "ELSE ended' = TRUE /\\ UNCHANGED acted",
      ),
  },
  {
    document,
    name: "The view ends on a read cut short",
    expectedRules: ["EndedOnlyWhenGone"],
    mutate: (spec) =>
      replaceExactlyOnce(spec, '(a.role = "none" /\\ a.complete)', '(a.role = "none")'),
  },
]
