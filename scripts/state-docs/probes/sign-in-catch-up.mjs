const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "enterprise-sign-in-catch-up"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "Admit a pair the view lists without learning the current revision while the authority is reachable",
    expectedRules: ["NoAdmitBehindProvider"],
    mutate: off("RefreshBeforeAdmit"),
  },
  {
    document,
    name: "Admit a sign-in that reached the authority while the view says the follower is catching up",
    expectedRules: ["NoAdmitBehindProvider"],
    mutate: off("CatchUpBeforeAdmit"),
  },
  {
    document,
    name: "Answer a bind while the follower is catching up",
    expectedRules: ["NoBindForGonePair"],
    mutate: off("BindGuard"),
  },
  {
    document,
    name: "During an outage, require the held view to say the follower has caught up",
    expectedRules: ["NoOutageLockout"],
    mutate: off("HeldViewInOutage"),
  },
  {
    document,
    name: "Witness: a window is admitted",
    expectedRules: ["Witness"],
    mutate: witness("NoSession"),
  },
  {
    document,
    name: "Witness: a new follower takes over behind the provider",
    expectedRules: ["Witness"],
    mutate: witness("NoTakeover"),
  },
  {
    document,
    name: "Witness: a window is admitted from the held view while the authority cannot be reached",
    expectedRules: ["Witness"],
    mutate: witness("NoOutageSignIn"),
  },
  {
    document,
    name: "Witness: a window is admitted after the new follower caught up",
    expectedRules: ["Witness"],
    mutate: witness("NoAdmitAfterCatchUp"),
  },
]
