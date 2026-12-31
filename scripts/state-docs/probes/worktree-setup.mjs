function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique worktree-setup action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const control = (name, expectedRules, before, after) => ({
  document: "gateway-worktree-setup",
  name,
  expectedRules,
  mutate: (spec) => replaceExactlyOnce(spec, before, after),
})

export const probes = [
  control(
    "Take a yes for whatever the project needs",
    ["RunsOnlyWhatIsAllowed"],
    `IF Allowed(needs)`,
    `IF answer = "yes"`,
  ),
  control(
    "Try again after the person turned it off",
    ["RunsOnlyWhatIsAllowed"],
    `/\\ folder = "there" /\\ Allowed(needs)`,
    `/\\ folder = "there"`,
  ),
  control(
    "Take the answer of an old card",
    ["ANoHolds"],
    `/\\ card # "none" /\\ card = needs /\\ Asks`,
    `/\\ card # "none" /\\ card = needs`,
  ),
  control(
    "Forget what was allowed before when another yes comes",
    ["AYesIsAskedOnce"],
    `lists' = lists \\cup {card}`,
    `lists' = {card}`,
  ),
  control(
    "Try again beside what a stop left running",
    ["OneAtATime"],
    `  /\\ programs = 0
  /\\ stands' = "running"`,
    `  /\\ programs < 2
  /\\ stands' = "running"`,
  ),
  control(
    "Say it still runs after Nessa stopped",
    ["NeverStuck"],
    `stands' = IF stands = "running" THEN "failed" ELSE stands`,
    `stands' = stands`,
  ),
  control(
    "Remove the folder while setup runs",
    ["NothingInAFolderThatWent"],
    `/\\ folder = "going" /\\ stands # "running" /\\ programs = 0`,
    `/\\ folder = "going" /\\ programs < 2`,
  ),
  control(
    "Remove the folder without knowing that all is gone",
    ["NothingInAFolderThatWent"],
    `/\\ stands # "running" /\\ programs = 0
  /\\ folder' = "gone"`,
    `/\\ stands # "running"
  /\\ folder' = "gone"`,
  ),
]
