const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "enterprise-person-facts"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "Let the follower and enterprise admins write one standing field",
    expectedRules: ["AdminDecisionHolds"],
    mutate: off("SplitStanding"),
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
    mutate: off("FeedWritesOnlyEnterprise"),
  },
  {
    document,
    name: "Take the provider's role in an organization of a served enterprise",
    expectedRules: ["RoleIsTheOrgs"],
    mutate: off("ProviderRoleOnlyOfOne"),
  },
  {
    document,
    name: "Witness: the provider adds a person back and the view shows them Active",
    expectedRules: ["Witness"],
    mutate: witness("NoReAdd"),
  },
  {
    document,
    name: "Witness: an organization admin makes someone admin",
    expectedRules: ["Witness"],
    mutate: witness("NoOrgAdmin"),
  },
  {
    document,
    name: "Witness: the provider's admin role reaches an enterprise of one's registry",
    expectedRules: ["Witness"],
    mutate: witness("NoProviderAdmin"),
  },
  {
    document,
    name: "Witness: the provider alone takes a person out",
    expectedRules: ["Witness"],
    mutate: witness("NoOutByProvider"),
  },
  {
    document,
    name: "Witness: the organization ends a membership locally",
    expectedRules: ["Witness"],
    mutate: witness("NoEndedMember"),
  },
  {
    document,
    name: "Witness: an enterprise admin removes a person",
    expectedRules: ["Witness"],
    mutate: witness("NoRemoved"),
  },
]
