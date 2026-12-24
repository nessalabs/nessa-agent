function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique thread-key action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const control = (name, expectedRules, ...edits) => ({
  document: "gateway-thread-key",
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
    "Start a message without a key",
    ["NothingWithoutAKey"],
    [`  /\\ saved # "none"\n`, ""],
  ),
  control(
    "Lend a key only to a machine that has none",
    ["ThePickedKeyRuns"],
    [`there' = read\n`, `there' = IF there = "none" THEN read ELSE there\n`],
  ),
  control(
    "Keep the key on a machine that rests",
    ["GoneWithTheMachine"],
    [`machine' = "rests" /\\ there' = "none"`, `machine' = "rests" /\\ there' = there`],
  ),
]
