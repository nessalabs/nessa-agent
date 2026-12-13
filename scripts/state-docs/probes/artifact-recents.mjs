const recents = "gateway-artifact-recents"

function replaceOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error(`The expected unique artifact-recents text was not found: ${before}`)
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

export const probes = [
  {
    document: recents,
    name: "Give a new head the place of its own recorded_at, so a clock step back moves the row behind the cursor",
    expectedRules: ["WalkNoRepeat"],
    mutate: (spec) =>
      replaceOnce(spec, "Floor(a, t) == Max(recent[a], t)", "Floor(a, t) == t"),
  },
  {
    document: recents,
    name: "Write the opened mark at every open, so a clock step back moves it back",
    expectedRules: ["WalkNoRepeat"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "Forward(a, t) == mark[a] = 0 \\/ t >= mark[a] + Thr",
        "Forward(a, t) == TRUE",
      ),
  },
  {
    document: recents,
    name: "Page by the key alone, strictly after it, so rows tied on the key are lost",
    expectedRules: ["WalkMissesNone"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "Below(k, c) == k[1] < c[1] \\/ (k[1] = c[1] /\\ k[2] < c[2])",
        "Below(k, c) == k[1] < c[1]",
      ),
  },
  {
    document: recents,
    name: "Page from the cursor inclusive",
    expectedRules: ["WalkNoRepeat"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "After(k) == cur = <<0, 0>> \\/ Below(k, cur)",
        "After(k) == cur = <<0, 0>> \\/ Below(k, cur) \\/ k = cur",
      ),
  },
]
