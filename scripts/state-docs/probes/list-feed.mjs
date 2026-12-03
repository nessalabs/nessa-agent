function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique list-feed action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

export const probes = [
  {
    document: "gateway-list-feed",
    name: "The boundary is the head when sent, not when read",
    expectedRules: ["Converges"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "through' = bound /\\ phase'",
        "through' = Top /\\ phase'",
      ),
  },
  {
    document: "gateway-list-feed",
    name: "A replacing frame is applied as a change",
    expectedRules: ["Converges"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "ELSE IF f.replace THEN None ELSE held[r]]",
        "ELSE held[r]]",
      ),
  },
]
