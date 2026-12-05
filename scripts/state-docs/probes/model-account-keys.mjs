const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const witness = (spec, claim) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

export const probes = [
  {
    document: "gateway-model-account-keys",
    name: "Run two key changes of one organization at once",
    expectedRules: ["FlagMeansKey"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nLocking == TRUE", "\nLocking == FALSE"),
        "\nControlScope == rev <= 2 /\\ crashes <= 1",
        "\nControlScope == rev <= 2 /\\ crashes = 0",
      ),
  },
  {
    document: "gateway-model-account-keys",
    name: "Record the request and the flag before writing the key",
    expectedRules: ["FlagMeansKey"],
    mutate: (spec) =>
      replaceOnce(spec, "\nSecretFirst == TRUE", "\nSecretFirst == FALSE"),
  },
  {
    document: "gateway-model-account-keys",
    name: "Leave the written key when the commit fails",
    expectedRules: ["FlagMeansKey"],
    mutate: (spec) => replaceOnce(spec, "\nRestore == TRUE", "\nRestore == FALSE"),
  },
  {
    document: "gateway-model-account-keys",
    name: "Witness: a set, then a clear, both answered",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        '~(\\E s \\in Sets : answered[s] = "applied" /\\ \\E c \\in Clears : answered[c] = "applied" /\\ last = c)',
      ),
  },
  {
    document: "gateway-model-account-keys",
    name: "Witness: a crash leaves a written key unanswered, and a later change is answered",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(spec, '~(leftover /\\ \\E r \\in Reqs : answered[r] = "applied")'),
  },
  {
    document: "gateway-model-account-keys",
    name: "Witness: a failed commit restores the key, and a later change is answered",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        '~(\\E f \\in Reqs : answered[f] = "failed" /\\ \\E a \\in Reqs : answered[a] = "applied")',
      ),
  },
]
