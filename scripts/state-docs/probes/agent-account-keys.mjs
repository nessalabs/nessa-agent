const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const witness = (spec, claim) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

export const probes = [
  {
    document: "gateway-agent-account-keys",
    name: "Run a key change and a removal of one account at once",
    expectedRules: ["NoKeyWithoutRow"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nLocking == TRUE", "\nLocking == FALSE"),
        "\nControlScope == rev <= 3 /\\ crashes <= 1",
        "\nControlScope == rev <= 3 /\\ crashes = 0",
      ),
  },
  {
    document: "gateway-agent-account-keys",
    name: "Set a key without looking whether the account is being removed",
    expectedRules: ["NoKeyWithoutRow"],
    mutate: (spec) =>
      replaceOnce(
        replaceOnce(spec, "\nActiveOnly == TRUE", "\nActiveOnly == FALSE"),
        "\nControlScope == rev <= 3 /\\ crashes <= 1",
        "\nControlScope == rev <= 3 /\\ crashes = 0",
      ),
  },
  {
    document: "gateway-agent-account-keys",
    name: "Record the request and the flag before writing the key",
    expectedRules: ["FlagMeansKey"],
    mutate: (spec) =>
      replaceOnce(spec, "\nSecretFirst == TRUE", "\nSecretFirst == FALSE"),
  },
  {
    document: "gateway-agent-account-keys",
    name: "Leave the written key when the commit fails",
    expectedRules: ["FlagMeansKey"],
    mutate: (spec) => replaceOnce(spec, "\nRestore == TRUE", "\nRestore == FALSE"),
  },
  {
    document: "gateway-agent-account-keys",
    name: "Read the key at a launch without waiting for a change in flight",
    expectedRules: ["RunsOnAnsweredKey"],
    mutate: (spec) => replaceOnce(spec, "\nReadLocked == TRUE", "\nReadLocked == FALSE"),
  },
  {
    document: "gateway-agent-account-keys",
    name: "Witness: a launch reads an answered key",
    expectedRules: ["Witness"],
    mutate: (spec) => witness(spec, "~(used # None)"),
  },
  {
    document: "gateway-agent-account-keys",
    name: "Witness: a key is answered, then the account is removed",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(spec, '~(row = "gone" /\\ \\E r \\in Sets : answered[r] = "applied")'),
  },
  {
    document: "gateway-agent-account-keys",
    name: "Witness: a key change on an account being removed is refused",
    expectedRules: ["Witness"],
    mutate: (spec) => witness(spec, '~(\\E r \\in Sets : answered[r] = "refused")'),
  },
  {
    document: "gateway-agent-account-keys",
    name: "Witness: a removal a crash stopped finishes after the restart",
    expectedRules: ["Witness"],
    mutate: (spec) => witness(spec, '~(crashes = 1 /\\ row = "gone")'),
  },
]
