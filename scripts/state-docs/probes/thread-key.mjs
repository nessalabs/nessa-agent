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
    [`  /\\ saved # "none"\n  /\\ turn' = "started"`, `  /\\ turn' = "started"`],
  ),
  control(
    "Send a message whose key was removed after it started",
    ["NothingWithoutAKey"],
    [`  /\\ saved # "none"\n  /\\ read' = saved`, `  /\\ read' = saved`],
  ),
  control(
    "Lend a key only to a machine that has none",
    ["ThePickedKeyRuns"],
    [`there' = saved\n`, `there' = IF there = "none" THEN saved ELSE there\n`],
  ),
  control(
    "Go on in the same session after the key changed",
    ["ThePickedKeyRuns"],
    [`IF session = read /\\ agent # "none"`, `IF agent # "none"`],
  ),
  control(
    "Start the new session while a message still runs in the one before",
    ["OneAtWork"],
    [`  /\\ session = read \\/ busy = "no"\n`, ""],
  ),
  control(
    "Keep the key on a machine that rests",
    ["GoneWithTheMachine"],
    [`machine' = "rests" /\\ there' = "none"`, `machine' = "rests" /\\ there' = there`],
  ),
]
