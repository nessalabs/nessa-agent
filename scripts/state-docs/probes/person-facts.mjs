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
    name: "Open a membership the organization ended when a view shows the person Active",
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
    name: "Let a served enterprise's organization take the provider's role",
    expectedRules: ["RoleIsTheOrgs"],
    mutate: off("ProviderRoleOnlyOfOne"),
  },
  {
    document,
    name: "Write a provider demotion of the organization's last admin through",
    expectedRules: ["LastAdminKept"],
    mutate: off("KeepLastAdmin"),
  },
  {
    document,
    name: "Witness: the provider adds the person back",
    expectedRules: ["Witness"],
    mutate: witness("NoReAdd"),
  },
  {
    document,
    name: "Witness: an organization admin makes the person an admin",
    expectedRules: ["Witness"],
    mutate: witness("NoOrgAdmin"),
  },
  {
    document,
    name: "Witness: the provider makes the person an admin",
    expectedRules: ["Witness"],
    mutate: witness("NoProviderAdmin"),
  },
  {
    document,
    name: "Witness: the provider alone has the person out",
    expectedRules: ["Witness"],
    mutate: witness("NoOutByProvider"),
  },
  {
    document,
    name: "Witness: the organization ends the membership",
    expectedRules: ["Witness"],
    mutate: witness("NoEndedMember"),
  },
  {
    document,
    name: "Witness: an enterprise admin removes the person",
    expectedRules: ["Witness"],
    mutate: witness("NoRemoved"),
  },
  {
    document,
    name: "Witness: the registry keeps its last admin against a provider demotion",
    expectedRules: ["Witness"],
    mutate: witness("NoKeptAdmin"),
  },
]
