function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique own-copies action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const control = (name, expectedRules, before, after) => ({
  document: "gateway-own-copies",
  name,
  expectedRules,
  mutate: (spec) => replaceExactlyOnce(spec, before, after),
})

export const probes = [
  control(
    "Forget a copy that stays",
    ["NeverForgotten"],
    `THEN kept' = TRUE /\\ keeper' = "kept it"`,
    `THEN kept' = kept /\\ keeper' = "kept it"`,
  ),
  control(
    "Remove the folder without looking again",
    ["NothingLost"],
    `/\\ keeper = "saw it saved"\n  /\\ IF folder = "work"`,
    `/\\ keeper = "saw it saved"\n  /\\ IF FALSE`,
  ),
  control(
    "Take back a whole copy like a half made one",
    ["NothingLost"],
    `/\\ chat = "none" /\\ record = "making"\n`,
    `/\\ chat = "none" /\\ record \\in {"making", "made"}\n`,
  ),
  control(
    "Delete the branch without looking at its commits",
    ["NothingLost"],
    `IF chat = "none" /\\ ~ahead`,
    `IF chat = "none"`,
  ),
  control(
    "Look at a kept copy as if it were not kept",
    ["KeptStays"],
    `IF folder = "work" \\/ kept`,
    `IF folder = "work"`,
  ),
  control(
    "Leave a copy that no chat came to alone",
    ["UnusedCopyGoes"],
    `/\\ keeper = "away" /\\ chat \\in {"none", "deleted"} /\\ record = "made"`,
    `/\\ keeper = "away" /\\ chat = "deleted" /\\ record = "made"`,
  ),
]
