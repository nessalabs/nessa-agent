const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "enterprise-identity-lift"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "Make the principal from the sign-in pair instead of the person id",
    expectedRules: ["PrincipalIsPerson"],
    mutate: off("PrincipalFromPerson"),
  },
  {
    document,
    name: "Admit a pair the view lists without learning the enterprise's current revision",
    expectedRules: ["NoAdmitBehindProvider"],
    mutate: off("RefreshBeforeAdmit"),
  },
  {
    document,
    name: "Admit from a view that does not list the person Active",
    expectedRules: ["AdmitOnlyListedActive"],
    mutate: off("ListedInView"),
  },
  {
    document,
    name: "Serve a request on the session alone, without the view's standing",
    expectedRules: ["NoServeOut"],
    mutate: off("CheckEachRequest"),
  },
  {
    document,
    name: "Admit while the view says the directory follower is catching up",
    expectedRules: ["NoAdmitBehindProvider"],
    mutate: off("CatchUpBeforeAdmit"),
  },
  {
    document,
    name: "Keep no view across a restart and admit a member the organization already has",
    expectedRules: ["AdmitOnlyListedActive"],
    mutate: off("PersistView"),
  },
  {
    document,
    name: "Witness: a window is admitted",
    expectedRules: ["Witness"],
    mutate: witness("NoSession"),
  },
  {
    document,
    name: "Witness: the person signs in again on a later view",
    expectedRules: ["Witness"],
    mutate: witness("NoReSignIn"),
  },
  {
    document,
    name: "Witness: the organization applies a view that has the person out",
    expectedRules: ["Witness"],
    mutate: witness("NoRemovedSeen"),
  },
  {
    document,
    name: "Witness: the directory follower is replaced",
    expectedRules: ["Witness"],
    mutate: witness("NoTakeover"),
  },
  {
    document,
    name: "Witness: a restarted organization still holds its view",
    expectedRules: ["Witness"],
    mutate: witness("NoKeptViewAfterRestart"),
  },
]
