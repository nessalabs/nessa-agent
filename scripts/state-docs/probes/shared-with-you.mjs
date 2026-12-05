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
    name: "The one view offers a step only the owner takes to a use share",
    expectedRules: ["OwnerStepsOnlyByOwner"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        'Viewer == IF owns THEN "owner" ELSE offered',
        'Viewer == IF owns \\/ offered = "use" THEN "owner" ELSE offered',
      ),
  },
  {
    document,
    name: "The gateway admits a step by what the sharee's window offered",
    expectedRules: ["ActedWithinShare"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "IF owns \\/ Rank(role) >= need",
        "IF owns \\/ Rank(offered) >= need",
      ),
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
