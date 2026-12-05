function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique team-members action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const document = "desktop-workspace-team-members"

export const probes = [
  {
    document,
    name: "Each add names the revision the page read, not the last answer's",
    expectedRules: ["QuietChangesLand"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "in' = in \\cup {p} /\\ rev' = rev + 1 /\\ known' = rev + 1",
        "in' = in \\cup {p} /\\ rev' = rev + 1 /\\ known' = known",
      ),
  },
  {
    document,
    name: "A refused batch keeps sending",
    expectedRules: ["StopsWhenRefused"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "THEN todo' = {} /\\ refused' = TRUE",
        "THEN todo' = todo /\\ refused' = TRUE",
      ),
  },
  {
    document,
    name: "The page does not read its people again after an add",
    expectedRules: ["ShowsOwnChange"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "/\\ mine' = rev + 1 /\\ todo' = todo \\ {p} /\\ needRead' = TRUE",
        "/\\ mine' = rev + 1 /\\ todo' = todo \\ {p} /\\ needRead' = needRead",
      ),
  },
  {
    document,
    name: "The gateway saves an add from any revision",
    expectedRules: ["SavedFromCurrent"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "(IF known # rev\n       THEN todo' = {}",
        "(IF FALSE\n       THEN todo' = {}",
      ),
  },
  {
    document,
    name: "An older answer replaces the revision the page learned from its own change",
    expectedRules: ["QuietChangesLand"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "known' = (IF readRev > known THEN readRev ELSE known)",
        "known' = readRev",
      ),
  },
]
