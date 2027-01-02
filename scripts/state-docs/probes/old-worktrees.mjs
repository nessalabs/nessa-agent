function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique old-worktrees action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const control = (name, expectedRules, before, after) => ({
  document: "gateway-old-worktrees",
  name,
  expectedRules,
  mutate: (spec) => replaceExactlyOnce(spec, before, after),
})

export const probes = [
  control(
    "Remove without saving what is there now",
    ["NothingLost"],
    `/\\ step = "clears" /\\ canSave /\\ Forgets
  /\\ saved' = TRUE`,
    `/\\ step = "clears" /\\ canSave /\\ Forgets
  /\\ saved' = FALSE`,
  ),
  control(
    "Don't ask whether it is turned on",
    ["OnlyWhenOn"],
    `/\\ kept /\\ on /\\ IsDue /\\ ~used /\\ IsQuiet`,
    `/\\ kept /\\ IsDue /\\ ~used /\\ IsQuiet`,
  ),
  control(
    "Don't look for a newer change",
    ["OnlyWhatIsOld"],
    `/\\ kept /\\ on /\\ IsDue /\\ ~used /\\ IsQuiet`,
    `/\\ kept /\\ on /\\ IsDue /\\ ~used`,
  ),
  control(
    "Don't ask whether a chat works in it",
    ["NotUnderAChat"],
    `/\\ IsDue /\\ ~used /\\ IsQuiet`,
    `/\\ IsDue /\\ IsQuiet`,
  ),
  control(
    "Don't look again before it goes",
    ["NotWhileItChanges"],
    `/\\ step = "clears" /\\ canSave /\\ Forgets`,
    `/\\ step \\in {"clears", "used"} /\\ canSave /\\ Forgets`,
  ),
  control(
    "Let one go that can't be saved",
    ["OnlyWhatCanBeSavedGoes"],
    `/\\ step = "clears" /\\ canSave /\\ Forgets
  /\\ saved' = TRUE`,
    `/\\ step = "clears" /\\ Forgets
  /\\ saved' = TRUE`,
  ),
  control(
    "Try again at once after it can't be saved",
    ["TriedOnceAWeek"],
    `/\\ since' = now /\\ tried'`,
    `/\\ since' = since /\\ tried'`,
  ),
  control(
    "Never count anew when the clock went back",
    ["NeverStuck"],
    `/\\ step = "idle" /\\ kept /\\ ~IsSet
  /\\ since' = now`,
    `/\\ step = "idle" /\\ kept /\\ since = None
  /\\ since' = now`,
  ),
]
