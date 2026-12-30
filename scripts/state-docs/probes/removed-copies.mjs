function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique removed-copies action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const control = (name, expectedRules, before, after) => ({
  document: "gateway-removed-copies",
  name,
  expectedRules,
  mutate: (spec) => replaceExactlyOnce(spec, before, after),
})

export const probes = [
  control(
    "Clear without comparing again",
    ["NothingLost"],
    `/\\ step = "written" /\\ saved = work`,
    `/\\ step = "written"`,
  ),
  control(
    "Clear before the kept record goes",
    ["NothingLost"],
    `  /\\ kept' = FALSE /\\ step' = "clears"
  /\\ UNCHANGED <<folder, work, saved, gone, canSave>>`,
    `  /\\ step' = "clears"
  /\\ UNCHANGED <<folder, work, saved, kept, gone, canSave>>`,
  ),
  control(
    "Bring the kept record back before the folder is whole",
    ["NothingLost"],
    `  /\\ folder' = "part"
  /\\ UNCHANGED <<work, saved, kept, gone, step, canSave>>
MakeWhole`,
    `  /\\ folder' = "part" /\\ kept' = TRUE
  /\\ UNCHANGED <<work, saved, gone, step, canSave>>
MakeWhole`,
  ),
  control(
    "Let go of the kept record without what was saved",
    ["NeverForgotten"],
    `  /\\ gone' = "clears" /\\ step' = "written"
  /\\ UNCHANGED <<folder, work, saved, kept, canSave>>`,
    `  /\\ step' = "written"
  /\\ UNCHANGED <<folder, work, saved, kept, gone, canSave>>`,
  ),
  control(
    "Save what can't be saved whole",
    ["OnlyWhatCanBeSavedGoes"],
    `/\\ gone = "none" /\\ canSave
`,
    `/\\ gone = "none"
`,
  ),
  control(
    "Say the folder is clear without clearing it",
    ["NothingIsLeftBehind"],
    `/\\ folder' = "none" /\\ gone' = "clear"`,
    `/\\ folder' = folder /\\ gone' = "clear"`,
  ),
  control(
    "Leave a half folder alone after a stop",
    ["NeverStuck"],
    `Settles == SettleKept \\/ SettleClears`,
    `Settles == SettleKept`,
  ),
]
