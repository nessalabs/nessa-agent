function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique share-dialog action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const document = "desktop-workspace-share-dialog"

export const probes = [
  {
    document,
    name: "A share change lands from any revision",
    expectedRules: ["SavedFromShown"],
    mutate: (spec) => replaceExactlyOnce(spec, "IF shownRev = rev", "IF TRUE"),
  },
  {
    document,
    name: "The window shows an answer whatever its sequence",
    expectedRules: ["ShownIsNewest"],
    mutate: (spec) => replaceExactlyOnce(spec, "IF a.seq > shownSeq", "IF TRUE"),
  },
]
