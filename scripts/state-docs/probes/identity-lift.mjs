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
    name: "List only published members in a served enterprise's view, so a first sign-in is never listed",
    expectedRules: ["FirstSignInListed"],
    mutate: off("ListCarried"),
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
    name: "Hold no view after a restart and admit a member the registry already has",
    expectedRules: ["AdmitOnlyListedActive"],
    mutate: off("PersistView"),
  },
  {
    document,
    name: "Answer a bind for a removed person",
    expectedRules: ["NoBindForRemoved"],
    mutate: off("BindRefusesRemoved"),
  },
  {
    document,
    name: "Leave an admin's removal out of the standing a view carries",
    expectedRules: ["RemovalReachesView"],
    mutate: off("RemovalInView"),
  },
  {
    document,
    name: "Witness: a window is admitted",
    expectedRules: ["Witness"],
    mutate: witness("NoSession"),
  },
  {
    document,
    name: "Witness: a window of a served enterprise's organization is admitted",
    expectedRules: ["Witness"],
    mutate: witness("NoServedSession"),
  },
  {
    document,
    name: "Witness: a window signs in again after its principal was made",
    expectedRules: ["Witness"],
    mutate: witness("NoReSignIn"),
  },
  {
    document,
    name: "Witness: a view lists a person who is out",
    expectedRules: ["Witness"],
    mutate: witness("NoRemovedSeen"),
  },
  {
    document,
    name: "Witness: a restarted organization keeps the view it held",
    expectedRules: ["Witness"],
    mutate: witness("NoKeptViewAfterRestart"),
  },
  {
    document,
    name: "Witness: the follower makes a person no organization bound yet",
    expectedRules: ["Witness"],
    mutate: witness("NoFollowerMadePerson"),
  },
]
