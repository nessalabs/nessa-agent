function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique away-place action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const control = (name, expectedRules, ...edits) => ({
  document: "gateway-away-place",
  name,
  expectedRules,
  mutate: (spec) =>
    edits.reduce(
      (text, [before, after]) => replaceExactlyOnce(text, before, after),
      spec,
    ),
})

export const probes = [
  control(
    "Forget a place once it is taken back",
    ["NeverHere"],
    [`site' = "gone"`, `site' = "none"`],
  ),
  control(
    "Delete the folder before saving that the place goes",
    ["OnlyWholePlaces"],
    [
      `site' = "leaving" /\\ keeper' = "away"\n  /\\ UNCHANGED <<thread, old, folder, ran>>`,
      `folder' = FALSE /\\ keeper' = "away"\n  /\\ UNCHANGED <<site, thread, old, ran>>`,
    ],
  ),
  control(
    "Leave a place that was never finished alone",
    ["UnusedPlaceGoes"],
    [
      `keeper = "away" /\\ old /\\ site \\in {"making", "ready"}`,
      `keeper = "away" /\\ old /\\ site = "ready"`,
    ],
  ),
]
