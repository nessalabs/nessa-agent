const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "enterprise-directory-paging"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "The cursor counts the rows already sent",
    expectedRules: ["FoundEveryStablePerson"],
    mutate: off("CursorIsKey"),
  },
  {
    document,
    name: "The next page starts at the cursor's key, not after it",
    expectedRules: ["NoDuplicate"],
    mutate: off("StrictlyAfter"),
  },
  {
    document,
    name: "A page lists every person, not only the view's",
    expectedRules: ["OnlyHeldPeople"],
    mutate: off("ReadHeldView"),
  },
  {
    document,
    name: "The cache applies a view that arrives late",
    expectedRules: ["NeverBack"],
    mutate: off("ApplyNewer"),
  },
  {
    document,
    name: "A page after a rename reads on from the old cursor",
    expectedRules: ["NoDuplicate"],
    mutate: off("RefuseChanged"),
  },
  {
    document,
    name: "Witness: a search finishes across a view change",
    expectedRules: ["Witness"],
    mutate: witness("NoChangedFinish"),
  },
  {
    document,
    name: "Witness: a search with the sibling Hidden finds the shared person",
    expectedRules: ["Witness"],
    mutate: witness("NoHiddenSearch"),
  },
  {
    document,
    name: "Witness: a page after a rename is refused",
    expectedRules: ["Witness"],
    mutate: witness("NoRefusal"),
  },
  {
    document,
    name: "Witness: a search started again finishes after a rename",
    expectedRules: ["Witness"],
    mutate: witness("NoRenamedFinish"),
  },
]
