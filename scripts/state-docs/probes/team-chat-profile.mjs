function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique team-chat-profile action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const document = "desktop-workspace-team-chat-profile"

export const probes = [
  {
    document,
    name: "A refused send leaves the composer quiet instead of asking",
    expectedRules: ["RefusalAsks"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        'Refused == phase\' = "picking"',
        'Refused == phase\' = "idle"',
      ),
  },
  {
    document,
    name: "A refused turn drops the draft",
    expectedRules: ["DraftKept"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "ELSE Refused /\\ UNCHANGED <<draft, mismatch>>)",
        "ELSE Refused /\\ draft' = FALSE /\\ UNCHANGED mismatch)",
      ),
  },
  {
    document,
    name: "The composer preselects one of several usable profiles",
    expectedRules: ["DefaultOnlyWhenOne"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "ELSE IF Cardinality(list) = 1 THEN CHOOSE p \\in list : TRUE",
        "ELSE IF list # {} THEN CHOOSE p \\in list : TRUE",
      ),
  },
  {
    document,
    name: "Send binds again when the last read shows the chat bound",
    expectedRules: ["NoSilentRevert"],
    mutate: (spec) =>
      replaceExactlyOnce(spec, "ELSE IF picked = None /\\ feed # None", "ELSE IF FALSE"),
  },
  {
    document,
    name: "A bind the gateway took leaves the shown binding as the old read said",
    expectedRules: ["RunsOnShown"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "THEN bound' = sentWith /\\ feed' = sentWith /\\ phase' = \"submitting\"",
        "THEN bound' = sentWith /\\ UNCHANGED feed /\\ phase' = \"submitting\"",
      ),
  },
  {
    document,
    name: "Send submits without binding",
    expectedRules: ["QuietSendLands"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        'Go(p) == phase\' = "binding"',
        'Go(p) == phase\' = "submitting"',
      ),
  },
  {
    document,
    name: "Send with no profile to show submits anyway",
    expectedRules: ["SendsWithProfile", "QuietSendLands"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        'THEN phase\' = "picking" /\\ UNCHANGED sentWith',
        'THEN phase\' = "submitting" /\\ UNCHANGED sentWith',
      ),
  },
]
