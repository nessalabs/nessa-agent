const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "enterprise-org-set"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "An organization joins while another enterprise still holds it",
    expectedRules: ["OneEnterprisePerOrg", "EveryOrgInOneEnterprise"],
    mutate: off("CheckOrgFree"),
  },
  {
    document,
    name: "An organization joins an enterprise that never invited it",
    expectedRules: ["JoinNeedsBothSides"],
    mutate: off("JoinNeedsInvite"),
  },
  {
    document,
    name: "An enterprise admin joins an organization that never accepted",
    expectedRules: ["JoinNeedsBothSides"],
    mutate: off("JoinNeedsAcceptance"),
  },
  {
    document,
    name: "An acceptance signed for another organization is taken",
    expectedRules: ["JoinNeedsBothSides"],
    mutate: off("ProofNamesOrg"),
  },
  {
    document,
    name: "A restored backup puts back an older revision number",
    expectedRules: ["RevisionNeverLowered"],
    mutate: off("CountUp"),
  },
  {
    document,
    name: "A change commits over a revision its writer never read",
    expectedRules: ["NoLostUpdate"],
    mutate: off("CheckRevision"),
  },
  {
    document,
    name: "An acceptance that was already used joins the organization again",
    expectedRules: ["InviteUsedOnce"],
    mutate: off("InviteSingleUse"),
  },
  {
    document,
    name: "An acceptance signed before the organization joined and left another enterprise still joins",
    expectedRules: ["AcceptanceNotReused"],
    mutate: off("AcceptanceCurrent"),
  },
  {
    document,
    name: "An organization that left is in no enterprise",
    expectedRules: ["EveryOrgInOneEnterprise"],
    mutate: off("SoloOnLeave"),
  },
  {
    document,
    name: "Witness: an organization joins",
    expectedRules: ["Witness"],
    mutate: witness("NoJoin"),
  },
  {
    document,
    name: "Witness: an organization leaves",
    expectedRules: ["Witness"],
    mutate: witness("NoLeft"),
  },
  {
    document,
    name: "Witness: an organization that left one enterprise joins another",
    expectedRules: ["Witness"],
    mutate: witness("NoMove"),
  },
  {
    document,
    name: "Witness: one enterprise holds two organizations",
    expectedRules: ["Witness"],
    mutate: witness("NoTwoOrgs"),
  },
  {
    document,
    name: "Witness: a writer holds a revision another admin has moved past",
    expectedRules: ["Witness"],
    mutate: witness("NoStaleWriter"),
  },
  {
    document,
    name: "Witness: an accepted invite is refused while another enterprise holds the org",
    expectedRules: ["Witness"],
    mutate: witness("NoWaitForOther"),
  },
  {
    document,
    name: "Witness: an acceptance signed before the organization moved is shown and refused",
    expectedRules: ["Witness"],
    mutate: witness("NoStaleAcceptance"),
  },
  {
    document,
    name: "Witness: an organization that left is alone in a new enterprise of one",
    expectedRules: ["Witness"],
    mutate: witness("NoSoloAgain"),
  },
  {
    document,
    name: "Witness: two enterprises invite the same organization",
    expectedRules: ["Witness"],
    mutate: witness("NoTwoInvites"),
  },
]
