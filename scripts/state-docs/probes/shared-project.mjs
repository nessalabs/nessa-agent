function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique shared-project action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const document = "desktop-workspace-shared-project"

export const probes = [
  {
    document,
    name: "The Chats tab takes an answer whatever its sequence",
    expectedRules: ["ListedIsNewest"],
    mutate: (spec) => replaceExactlyOnce(spec, "IF a.seq > shownSeq", "IF TRUE"),
  },
  {
    document,
    name: "The gateway admits a chat by the window's list",
    expectedRules: ["ReadWithinShare"],
    mutate: (spec) =>
      replaceExactlyOnce(spec, "Admit(c) == c \\in Reached", "Admit(c) == c \\in listed"),
  },
  {
    document,
    name: "A complete answer adds to the list instead of replacing it",
    expectedRules: ["ListedIsNewest"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "(IF a.complete THEN a.rows ELSE listed \\cup a.rows)",
        "(listed \\cup a.rows)",
      ),
  },
  {
    document,
    name: "The tab strip offers the owner's tabs to everyone",
    expectedRules: ["NoTabOnlyTheOwnerHas"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        'OffersOwnerTabs(v) == v = "owner"',
        "OffersOwnerTabs(v) == TRUE",
      ),
  },
]
