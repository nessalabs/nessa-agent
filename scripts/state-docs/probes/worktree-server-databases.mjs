function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique worktree-server-databases action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const control = (name, expectedRules, before, after) => ({
  document: "gateway-worktree-server-databases",
  name,
  expectedRules,
  mutate: (spec) => replaceExactlyOnce(spec, before, after),
})

export const probes = [
  control(
    "Leave the project's address when there is no copy",
    ["NeverTheirDatabase"],
    `/\\ word' = "missing" /\\ isNew' = FALSE
  /\\ UNCHANGED <<chat, folder, address, times, listed, base,`,
    `/\\ word' = "missing" /\\ isNew' = FALSE /\\ address' = "theirs"
  /\\ UNCHANGED <<chat, folder, times, listed, base,`,
  ),
  control(
    "Replace a database that isn't on the list",
    ["TheirsStays"],
    `/\\ (base = "none" \\/ ~isNew)`,
    "",
  ),
  control(
    "Keep a taken name on the list",
    ["TheirsStays"],
    `/\\ listed' = FALSE /\\ isNew' = FALSE /\\ word' = "missing"
  /\\ UNCHANGED <<chat, folder, address, times, base,`,
    `/\\ isNew' = FALSE /\\ word' = "missing"
  /\\ UNCHANGED <<chat, folder, address, times, listed, base,`,
  ),
  control(
    "Make the copy under its own name",
    ["NoHalfCopy"],
    `/\\ aside' = TRUE
  /\\ UNCHANGED <<chat, folder, address, times, listed, isNew, base,`,
    `/\\ aside' = TRUE /\\ base' = "half"
  /\\ UNCHANGED <<chat, folder, address, times, listed, isNew,`,
  ),
  control(
    "Make the copy before its name is written down",
    ["NothingIsLeftUnlisted"],
    `/\\ address = "own" /\\ listed
  /\\ server = "on"`,
    `/\\ address = "own"
  /\\ server = "on"`,
  ),
  control(
    "Forget a name while its database is there",
    ["NothingIsLeftUnlisted"],
    `/\\ folder = "none" /\\ base = "none" /\\ ~aside`,
    `/\\ folder = "none"`,
  ),
  control(
    "Begin before it is known what is missing",
    ["SaidWhatIsMissing"],
    `/\\ word # "none" /\\ folder' = "ready"`,
    `/\\ folder' = "ready"`,
  ),
  control(
    "Drop the copy of a worktree that is there",
    ["CopiedIsThere"],
    `/\\ folder = "none" /\\ (base # "none" \\/ aside)`,
    `/\\ (base # "none" \\/ aside)`,
  ),
]
