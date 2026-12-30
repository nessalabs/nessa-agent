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
    "Save an older state than the folder has",
    ["NothingLost"],
    `  /\\ step = "aside" /\\ canSave
  /\\ saved' = work`,
    `  /\\ step = "aside" /\\ canSave
  /\\ saved' = 0`,
  ),
  control(
    "Clear before the kept record goes",
    ["NothingLost"],
    `  /\\ kept' = FALSE /\\ step' = "clears"
  /\\ UNCHANGED <<home, aside, work, saved, gone, canSave>>
ClearPart`,
    `  /\\ step' = "clears"
  /\\ UNCHANGED <<home, aside, work, saved, kept, gone, canSave>>
ClearPart`,
  ),
  control(
    "Bring the kept record back before the folder is whole",
    ["NothingLost"],
    `  /\\ aside' = "part"
  /\\ UNCHANGED <<home, work, saved, kept, gone, step, canSave>>
MakeWhole`,
    `  /\\ aside' = "part" /\\ kept' = TRUE
  /\\ UNCHANGED <<home, work, saved, gone, step, canSave>>
MakeWhole`,
  ),
  control(
    "Go home and leave the other folder there",
    ["OnlyOneIsWhole"],
    `/\\ home' = "whole" /\\ aside' = "none" /\\ step' = "there"
  /\\ UNCHANGED <<work,`,
    `/\\ home' = "whole" /\\ step' = "there"
  /\\ UNCHANGED <<aside, work,`,
  ),
  control(
    "Let go of the kept record without what was saved",
    ["NeverForgotten"],
    `  /\\ gone' = "clears" /\\ step' = "written"
  /\\ UNCHANGED <<home, aside, work, saved, kept, canSave>>`,
    `  /\\ step' = "written"
  /\\ UNCHANGED <<home, aside, work, saved, kept, gone, canSave>>`,
  ),
  control(
    "Save what can't be saved whole",
    ["OnlyWhatCanBeSavedGoes"],
    `/\\ step = "aside" /\\ canSave
`,
    `/\\ step = "aside"
`,
  ),
  control(
    "Say the folder is clear without clearing it",
    ["NothingIsLeftBehind"],
    `/\\ aside' = "none" /\\ gone' = "clear"
  /\\ UNCHANGED <<home,`,
    `/\\ gone' = "clear"
  /\\ UNCHANGED <<aside, home,`,
  ),
  control(
    "Leave the folder aside after a stop",
    ["NeverStuck"],
    `Settles == SettleHome \\/ SettleThere`,
    `Settles == SettleThere`,
  ),
]
