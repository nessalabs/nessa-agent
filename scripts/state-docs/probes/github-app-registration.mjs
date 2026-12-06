const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const witness = (spec, claim) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

const control = (name) => (spec) =>
  replaceOnce(spec, `\n${name} == TRUE`, `\n${name} == FALSE`)

const document = "gateway-github-app-registration"

export const probes = [
  {
    document,
    name: "Take the callback and the confirm page from any browser session",
    expectedRules: ["OwnAppOnly"],
    mutate: control("SessionBound"),
  },
  {
    document,
    name: "Store the converted App without the admin confirming it",
    expectedRules: ["OwnAppOnly"],
    mutate: control("ConfirmStep"),
  },
  {
    document,
    name: "Let a later registration replace the stored one",
    expectedRules: ["RegisteredOnce"],
    mutate: control("CreateOnce"),
  },
  {
    document,
    name: "Witness: an App is registered",
    expectedRules: ["Witness"],
    mutate: (spec) => witness(spec, "registered = None"),
  },
  {
    document,
    name: "Witness: a forged callback from another session ends the attempt",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        '~(\\E n \\in Nonces : attempt[n] = "ended" /\\ pending[n] = None /\\ registered = None /\\ n \\in leaked)',
      ),
  },
  {
    document,
    name: "Witness: a second confirmed attempt replaces nothing",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        '~(\\A n \\in Nonces : attempt[n] = "ended" /\\ registered = "own" /\\ writes = 1)',
      ),
  },
]
