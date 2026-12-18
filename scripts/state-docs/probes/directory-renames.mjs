const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "enterprise-directory-renames"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "A page after a rename reads on from the cursor",
    expectedRules: ["FoundEveryStablePerson"],
    mutate: off("RefuseChanged"),
  },
  {
    document,
    name: "Each cursor carries the revision of its own page's view",
    expectedRules: ["NoDuplicate"],
    mutate: off("KeepSearchRev"),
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
