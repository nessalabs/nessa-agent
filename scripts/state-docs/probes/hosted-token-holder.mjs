const replaceOnce = (spec, from, to) => {
  if (spec.split(from).length !== 2) throw new Error(`not found once: ${from}`)
  return spec.replace(from, to)
}
const scoped = (spec, from, to, scope) =>
  replaceOnce(
    replaceOnce(spec, from, to),
    "\nControlScope == TRUE",
    `\nControlScope == ${scope}`,
  )
const refreshOnly = "attempt = 0"

export const probes = [
  {
    document: "auth-hosted-token-holder",
    name: "A refresh lets go of the tokens while the provider answers, even with a compare on the write",
    expectedRules: ["SignInKept"],
    mutate: (spec) =>
      scoped(
        replaceOnce(spec, "\nSingleFlight == TRUE", "\nSingleFlight == FALSE"),
        "\nCompareOnWrite == FALSE",
        "\nCompareOnWrite == TRUE",
        refreshOnly,
      ),
  },
  {
    document: "auth-hosted-token-holder",
    name: "A refresh neither holds the tokens nor compares before it writes",
    expectedRules: ["SignOutSticks", "SignInKept"],
    mutate: (spec) =>
      scoped(spec, "\nSingleFlight == TRUE", "\nSingleFlight == FALSE", refreshOnly),
  },
  {
    document: "auth-hosted-token-holder",
    name: "A sign-out writes without taking the tokens a refresh holds",
    expectedRules: ["SignOutSticks"],
    mutate: (spec) =>
      scoped(spec, "\nPersonHolds == TRUE", "\nPersonHolds == FALSE", refreshOnly),
  },
  {
    document: "auth-hosted-token-holder",
    name: "A refresh forgets the sign-in when the provider is only busy",
    expectedRules: ["SignInKept"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nForgetOnlyDeadGrant == TRUE",
        "\nForgetOnlyDeadGrant == FALSE",
        refreshOnly,
      ),
  },
  {
    document: "auth-hosted-token-holder",
    name: "A connection of a replaced gateway entry reads the new entry's tokens",
    expectedRules: ["SignInKept"],
    mutate: (spec) =>
      scoped(spec, "\nEntryFenced == TRUE", "\nEntryFenced == FALSE", refreshOnly),
  },
  {
    document: "auth-hosted-token-holder",
    name: "An attempt adds the gateway without checking it is still current",
    expectedRules: ["NoAddAfterCancel"],
    mutate: (spec) =>
      replaceOnce(spec, "\nAttemptChecked == TRUE", "\nAttemptChecked == FALSE"),
  },
  {
    document: "auth-hosted-token-holder",
    name: "A code exchange holds its tokens after a sign-out or a newer sign-in replaced them",
    expectedRules: ["SignOutSticks"],
    mutate: (spec) =>
      scoped(spec, "\nExchangeFenced == TRUE", "\nExchangeFenced == FALSE", refreshOnly),
  },
  {
    document: "auth-hosted-token-holder",
    name: "Witness: refreshes, a cancelled attempt and a replaced code exchange all happen",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "\nWitness == TRUE",
        '\nWitness == ~(store = 3 /\\ out = FALSE /\\ cancelled # {} /\\ late = "done" /\\ lateTok # 3)',
      ),
  },
]
