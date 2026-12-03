function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique team-owners action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const document = "desktop-workspace-team-owners"

export const probes = [
  {
    document,
    name: "The gateway checks only the owner the work leaves",
    expectedRules: ["GivenOnlyWhenReached"],
    mutate: (spec) =>
      replaceExactlyOnce(spec, "IF Reaches(to) /\\ Reaches(owner)", "IF Reaches(owner)"),
  },
  {
    document,
    name: "A team that owns work is deleted",
    expectedRules: ["OwnedByLive"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        'Delete == rev < MaxRev /\\ live /\\ owner # "team" /\\',
        "Delete == rev < MaxRev /\\ live /\\",
      ),
  },
  {
    document,
    name: "A team change is saved from any revision",
    expectedRules: ["SavedFromCurrent"],
    mutate: (spec) => replaceExactlyOnce(spec, "IF shownRev = rev", "IF TRUE"),
  },
  {
    document,
    name: "An answer is shown whatever its sequence",
    expectedRules: ["ShownIsNewest"],
    mutate: (spec) => replaceExactlyOnce(spec, "IF a.seq > shownSeq", "IF TRUE"),
  },
  {
    document,
    name: "An answer read for another page is shown for this one",
    expectedRules: ["ShownIsOwnKey"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "IF a.seq > shownSeq /\\ a.seq >= from",
        "IF a.seq > shownSeq",
      ),
  },
]
