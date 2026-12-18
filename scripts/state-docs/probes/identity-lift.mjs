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
    name: "Let the organization mint its own principal for a pair its view does not list",
    expectedRules: ["PrincipalIsPerson"],
    mutate: off("ResolveAtEnterprise"),
  },
  {
    document,
    name: "Admit a first sign-in from a view older than its bind",
    expectedRules: ["NoRemovedSignIn"],
    mutate: off("WaitForBindRevision"),
  },
  {
    document,
    name: "Admit from the standing copied at first sign-in instead of the view",
    expectedRules: ["NotServedOut"],
    mutate: off("AdmitFromView"),
  },
  {
    document,
    name: "Keep sessions when an applied view takes the person out",
    expectedRules: ["NotServedOut"],
    mutate: off("EndOnApply"),
  },
  {
    document,
    name: "Let a view showing the person Active open a membership the organization ended",
    expectedRules: ["LocalEndHolds"],
    mutate: off("KeepLocalEnd"),
  },
  {
    document,
    name: "Let a provider role fact write the organization's role directly",
    expectedRules: ["RoleIsTheOrgs"],
    mutate: off("FeedWritesOnlyStanding"),
  },
  {
    document,
    name: "Take the provider's role in an organization of a served enterprise",
    expectedRules: ["RoleIsTheOrgs"],
    mutate: off("ProviderRoleOnlyOfOne"),
  },
  {
    document,
    name: "Bind before a new directory follower has caught up",
    expectedRules: ["NoStaleBind"],
    mutate: off("CatchUpBeforeBind"),
  },
  {
    document,
    name: "Witness: a window is admitted",
    expectedRules: ["Witness"],
    mutate: witness("NoSession"),
  },
  {
    document,
    name: "Witness: an organization admin in a served enterprise makes someone admin",
    expectedRules: ["Witness"],
    mutate: witness("NoServedRole"),
  },
  {
    document,
    name: "Witness: the provider's admin role reaches an enterprise of one's registry",
    expectedRules: ["Witness"],
    mutate: witness("NoProviderAdmin"),
  },
  {
    document,
    name: "Witness: the organization applies a removal",
    expectedRules: ["Witness"],
    mutate: witness("NoRemovalSeen"),
  },
  {
    document,
    name: "Witness: a restored person is served again",
    expectedRules: ["Witness"],
    mutate: witness("NoRestoredSession"),
  },
  {
    document,
    name: "Witness: the organization ends a membership locally",
    expectedRules: ["Witness"],
    mutate: witness("NoEndedMember"),
  },
  {
    document,
    name: "Witness: the directory follower is replaced",
    expectedRules: ["Witness"],
    mutate: witness("NoTakeover"),
  },
]
