function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique linked-folder action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const control = (name, expectedRules, before, after) => ({
  document: "gateway-linked-folder",
  name,
  expectedRules,
  mutate: (spec) => replaceExactlyOnce(spec, before, after),
})

export const probes = [
  control(
    "Do it without looking at the link",
    ["OnlyWhileLinked"],
    `IF link = "live"\n`,
    `IF TRUE\n`,
  ),
  control(
    "Take the link back between the decision and the use",
    ["OnlyWhileLinked"],
    `/\\ link = "live" /\\ changes < MaxChanges /\\ home # "decided"`,
    `/\\ link = "live" /\\ changes < MaxChanges`,
  ),
  control(
    "Do it before it is noted",
    ["NotedFirst"],
    `/\\ noted' = TRUE\n`,
    `/\\ UNCHANGED noted\n`,
  ),
  control(
    "Hand a request over again when nothing is heard",
    ["AtMostOnce"],
    `/\\ box = "taken" /\\ box' = "unknown"`,
    `/\\ box = "taken" /\\ box' = "asked"`,
  ),
  control(
    "Say that nothing was done when the answer is late",
    ["SaysWhatHappened"],
    `/\\ box = "taken" /\\ box' = "unknown"`,
    `/\\ box = "taken" /\\ box' = "unreached"`,
  ),
]
