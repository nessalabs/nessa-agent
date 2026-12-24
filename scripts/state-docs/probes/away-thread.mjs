function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique away-thread action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const control = (name, expectedRules, ...edits) => ({
  document: "gateway-away-thread",
  name,
  expectedRules,
  mutate: (spec) =>
    edits.reduce(
      (text, [before, after]) => replaceExactlyOnce(text, before, after),
      spec,
    ),
})

const within = (condition) => [
  `Scope == wrong = "nothing"`,
  `Scope == wrong = "nothing" /\\ (\\A t \\in Threads : ${condition})`,
]

export const probes = [
  control(
    "Take a machine without asking for room",
    ["NeverMoreThanAllowed"],
    [`~held[t] /\\ Room`, `~held[t]`],
    within(`work[t] = "home" /\\ ~done[t]`),
  ),
  control(
    "Let go of the machine before it is deleted",
    ["NothingRunsUnseen"],
    [`held[t] /\\ vm[t] = "none" /\\ work[t] = "home" /\\ (done`, `held[t] /\\ (done`],
    within(`work[t] = "home"`),
  ),
  control(
    "Start the agent before the files arrived",
    ["WorksOnTheLatest"],
    [
      `turn[t] = "running" /\\ work[t] = "there" /\\ vm`,
      `turn[t] = "running" /\\ work[t] \\in {"going", "there"} /\\ vm`,
    ],
    within(`~done[t]`),
  ),
  control(
    "Bring files home while the gateway there still owes the turn",
    ["WorksOnTheLatest"],
    [
      `work[t] = "there" /\\ far[t] = "rests" /\\ vm`,
      `work[t] = "there" /\\ far[t] # "runs" /\\ vm`,
    ],
    within(`~done[t]`),
  ),
  control(
    "Delete the machine of a done thread without its files",
    ["WorkIsNeverDeleted"],
    [`vm[t] # "none" /\\ work[t] = "home"`, `vm[t] # "none"`],
  ),
  control(
    "Stop a machine while the turn runs",
    ["NeverStoppedAtWork"],
    [
      `turn[t] = "idle" /\\ held[t] /\\ vm[t] = "running"`,
      `held[t] /\\ vm[t] = "running"`,
    ],
  ),
  control(
    "Save home before the files came",
    ["HomeIsTrue", "WorkIsNeverDeleted"],
    [`work[t] = "returning" /\\ latest[t] = "here"`, `work[t] = "returning"`],
    within(`~asked[t]`),
  ),
  control(
    "Never bring files home without a turn",
    ["DoneMachineGoes"],
    [
      `work[t] = "there" /\\ far[t] = "rests" /\\ vm`,
      `turn[t] = "running" /\\ work[t] = "there" /\\ far[t] = "rests" /\\ vm`,
    ],
  ),
]
