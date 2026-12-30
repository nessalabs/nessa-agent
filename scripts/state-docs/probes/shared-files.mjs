function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique shared-files action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const control = (name, expectedRules, before, after) => ({
  document: "gateway-shared-files",
  name,
  expectedRules,
  mutate: (spec) => replaceExactlyOnce(spec, before, after),
})

export const probes = [
  control(
    "Trust a shared file without reading it",
    ["HoldsTheBranch"],
    `known' = {f \\in Files : copy[f] = "branch"}`,
    `known' = {f \\in Files : copy[f] # "none"}`,
  ),
  control(
    "Compare a shared file as Git would commit it",
    ["HoldsTheBranch"],
    `known' = {f \\in Files : copy[f] = "branch"}`,
    `known' = {f \\in Files : copy[f] \\in {"branch", "alike"}}`,
  ),
  control(
    "Give both folders the same file",
    ["ProjectIsLeftAlone"],
    `/\\ hurt' = hurt\n`,
    `/\\ hurt' = (hurt \\/ f \\in shared)\n`,
  ),
  control(
    "Clear the folder while files are still being shared",
    ["NothingComesBack"],
    `step' = IF working THEN step ELSE "clears"`,
    `step' = "clears"`,
  ),
  control(
    "Share although it is turned off",
    ["SharesOnlyWhenAsked"],
    `/\\ step' = IF choice THEN "shares" ELSE "writes"\n  /\\ working' = choice /\\ canShare' = (canShare /\\ choice)`,
    `/\\ step' = "shares"\n  /\\ working' = TRUE /\\ canShare' = canShare`,
  ),
  control(
    "Give up when the disk can't share",
    ["EndsOnlyWhenLate"],
    `step' = IF late THEN "clears" ELSE "checks"`,
    `step' = IF late \\/ ~canShare THEN "clears" ELSE "checks"`,
  ),
  control(
    "Wait for the disk to share every file",
    ["AlwaysGoesOn"],
    `StopSharing ==\n  /\\ working\n`,
    `StopSharing ==\n  /\\ working /\\ canShare\n`,
  ),
]
