function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique worktree-databases action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const control = (name, expectedRules, before, after) => ({
  document: "gateway-worktree-databases",
  name,
  expectedRules,
  mutate: (spec) => replaceExactlyOnce(spec, before, after),
})

export const probes = [
  control(
    "Take the .env files as they are",
    ["NeverTheirDatabase"],
    `address' = "own"`,
    `address' = "theirs"`,
  ),
  control(
    "Copy straight to the place",
    ["NoHalfCopy"],
    `copying' = [copying EXCEPT ![d] = TRUE]
  /\\ UNCHANGED <<chat, folder, address, file, kept, told, late>>`,
    `copying' = [copying EXCEPT ![d] = TRUE]
  /\\ file' = [file EXCEPT ![d] = "half"]
  /\\ UNCHANGED <<chat, folder, address, kept, told, late>>`,
  ),
  control(
    "Begin while copies are still made",
    ["SaidWhatIsMissing", "NoHalfCopy"],
    `  /\\ \\A d \\in Databases : kept[d] # "none"\n  /\\ folder' = "ready"`,
    `  /\\ folder' = "ready"`,
  ),
  control(
    "Say nothing about a failed copy",
    ["SaidWhatIsMissing"],
    `told' = kept\n`,
    `told' = [d \\in Databases |-> IF kept[d] = "missing" THEN "none" ELSE kept[d]]\n`,
  ),
  control(
    "Leave the files when what was done can't be kept",
    ["NoFileWithoutAWord"],
    `WordIsNotKept ==
  /\\ folder = "being made" /\\ FolderGoes
  /\\ UNCHANGED <<chat, told>>`,
    `WordIsNotKept ==
  /\\ folder = "being made" /\\ folder' = "ready"
  /\\ kept' = [d \\in Databases |-> "none"]
  /\\ UNCHANGED <<chat, address, file, copying, told, late>>`,
  ),
]
