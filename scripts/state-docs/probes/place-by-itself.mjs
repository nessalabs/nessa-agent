function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique place-by-itself action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const control = (name, expectedRules, before, after) => ({
  document: "gateway-place-by-itself",
  name,
  expectedRules,
  mutate: (spec) => replaceExactlyOnce(spec, before, after),
})

export const probes = [
  control(
    "Give it a worktree although something is not committed",
    ["NothingLeftOut"],
    `IF seen = "clean" THEN "makes"`,
    `IF seen # "has one" THEN "makes"`,
  ),
  control(
    "Decide again for a chat that is there",
    ["StaysWhereItStarted", "WorksInItsOnlyPlace"],
    `IF chat = "none" THEN "looks" ELSE "idle"`,
    `"looks"`,
  ),
  control(
    "Forget the worktree an earlier try made",
    ["WorksInItsOnlyPlace"],
    `/\\ chat' = IF copy = "made" THEN "in its copy" ELSE "in the folder"`,
    `/\\ chat' = "in the folder"`,
  ),
  control(
    "Refuse the message when the worktree could not be made",
    ["RefusedOnlyForWhatIsLeft"],
    `copy' = "none" /\\ step' = "opens"`,
    `copy' = "none" /\\ step' = "refused"`,
  ),
  control(
    "Open the chat although a half made worktree is left",
    ["WorksInItsOnlyPlace"],
    `     \\/ copy' = "half" /\\ step' = "refused"\n  /\\ seen'`,
    `     \\/ copy' = "half" /\\ step' = "opens"\n  /\\ seen'`,
  ),
  control(
    "Refuse the message when something is not committed",
    ["AlwaysGoesOn"],
    `/\\ step = "looks" /\\ seen # "none"`,
    `/\\ step = "looks" /\\ seen \\in {"has one", "clean"}`,
  ),
]
