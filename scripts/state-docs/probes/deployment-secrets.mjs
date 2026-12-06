const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const off = (spec, guard) =>
  replaceOnce(spec, `\n${guard} == TRUE`, `\n${guard} == FALSE`)

const witness = (spec, claim) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

const document = "gateway-deployment-secrets"

export const probes = [
  {
    document,
    name: "Let a write land whatever revision the row is at",
    expectedRules: ["OneSigner"],
    mutate: (spec) => off(spec, "Cas"),
  },
  {
    document,
    name: "Let a write below the fence land",
    expectedRules: ["DeposedNeverWrites"],
    mutate: (spec) =>
      replaceOnce(
        off(spec, "Fencing"),
        "\nControlScope == last <= 3 /\\ changes <= 1",
        "\nControlScope == last <= 2 /\\ changes = 0",
      ),
  },
  {
    document,
    name: "Start a row made again at revision 1",
    expectedRules: ["NoLostUpdate"],
    mutate: (spec) =>
      replaceOnce(
        off(spec, "Fresh"),
        "\nControlScope == last <= 3 /\\ changes <= 1",
        "\nControlScope == last <= 4 /\\ changes <= 2 /\\ ~staleCreate /\\ ~staleReplace",
      ),
  },
  {
    document,
    name: "Sign with the made key after a stale create",
    expectedRules: ["OneSigner"],
    mutate: (spec) => off(spec, "AdoptStored"),
  },
  {
    document,
    name: "Witness: a caller loses the create and signs with the winner's key",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        "~(staleCreate /\\ changes = 0 /\\ \\E w, l \\in Callers : w # l /\\ signs[l] = w /\\ signs[w] = w)",
      ),
  },
  {
    document,
    name: "Witness: a deposed caller is refused after its successor wrote",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        '~(\\E o \\in Old, n \\in New : pc[o] = "out" /\\ row = n)',
      ),
  },
  {
    document,
    name: "Witness: a replace is refused as stale",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        "~(staleReplace /\\ changes > 0)",
      ),
  },
]
