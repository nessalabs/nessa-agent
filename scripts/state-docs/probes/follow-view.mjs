function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique follow-view action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

export const probes = [
  {
    document: "gateway-follow-view",
    name: "A view that is not whole yet replaces a whole one",
    expectedRules: ["NeverBack"],
    mutate: (spec) => replaceExactlyOnce(spec, "(read.more \\/ Behind)", "FALSE"),
  },
  {
    document: "gateway-follow-view",
    name: "A copy that starts over replaces a longer view",
    expectedRules: ["NeverBack"],
    mutate: (spec) =>
      replaceExactlyOnce(
        replaceExactlyOnce(spec, "(read.more \\/ Behind)", "read.more"),
        "name < MaxRestores",
        "FALSE",
      ),
  },
  {
    document: "gateway-follow-view",
    name: "Views do not say that the gateway was restored",
    expectedRules: ["Settles"],
    mutate: (spec) =>
      replaceExactlyOnce(spec, "read.name = shown.name /\\ read.at", "read.at"),
  },
  {
    document: "gateway-follow-view",
    name: "A read of part of the history rests",
    expectedRules: ["Settles"],
    mutate: (spec) => replaceExactlyOnce(spec, "woken' = (at < head)", "woken' = FALSE"),
  },
  {
    document: "gateway-follow-view",
    name: "What runs wakes no read",
    expectedRules: ["Settles"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "live' = live + 1 /\\ woken' = TRUE",
        "live' = live + 1 /\\ UNCHANGED woken",
      ),
  },
  {
    document: "gateway-follow-view",
    name: "A new connection is told only what changes later",
    expectedRules: ["Settles"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "read' = Nothing /\\ told' = Nothing /\\ woken' = TRUE",
        "read' = Nothing /\\ told' = Nothing /\\ UNCHANGED woken",
      ),
  },
]
