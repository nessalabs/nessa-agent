function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique follow-list action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

export const probes = [
  {
    document: "gateway-follow-list",
    name: "A chat that left one catalogue is told as gone without a look at the others",
    expectedRules: ["Converges"],
    mutate: (spec) =>
      replaceExactlyOnce(spec, "ListedNow == at # Nowhere", "ListedNow == FALSE"),
  },
  {
    document: "gateway-follow-list",
    name: "The place names the newest heads, not those the walk met",
    expectedRules: ["Converges"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "/\\ mark' = met /\\ telling' = FALSE",
        "/\\ mark' = head /\\ telling' = FALSE",
      ),
  },
]
