const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "enterprise-cross-org-share"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "Share with a person whose only org has left",
    expectedRules: ["GrantNeedsBothRules"],
    mutate: off("CheckJoinedAtGrant"),
  },
  {
    document,
    name: "Share out while the resource org's sharing_out is Off",
    expectedRules: ["GrantNeedsBothRules"],
    mutate: off("CheckSharingOutAtGrant"),
  },
  {
    document,
    name: "Share with an org whose sharing_in is Off",
    expectedRules: ["GrantNeedsBothRules"],
    mutate: off("CheckSharingInAtGrant"),
  },
  {
    document,
    name: "Write a grant an older view admitted (grant races the view advance)",
    expectedRules: ["GrantNeedsBothRules"],
    mutate: off("DecideGrantAtWrite"),
  },
  {
    document,
    name: "Write a cross-org grant while the resource org's view is past its maximum age",
    expectedRules: ["GrantNeedsFreshView"],
    mutate: off("CheckFreshAtGrant"),
  },
  {
    document,
    name: "Admit a visitor from an org that has left",
    expectedRules: ["AccessNeedsBothRulesNow"],
    mutate: off("CheckJoinedAtAccess"),
  },
  {
    document,
    name: "Let sharing_out Off stop new shares only, not access",
    expectedRules: ["AccessNeedsBothRulesNow"],
    mutate: off("CheckSharingOutAtAccess"),
  },
  {
    document,
    name: "Let sharing_in Off stop new shares only, not access",
    expectedRules: ["AccessNeedsBothRulesNow"],
    mutate: off("CheckSharingInAtAccess"),
  },
  {
    document,
    name: "Keep a team's share after its org leaves",
    expectedRules: ["NoShareAfterLeave"],
    mutate: off("LeaveEndsTeamShares"),
  },
  {
    document,
    name: "Keep a person's share after their last path leaves",
    expectedRules: ["NoShareAfterLeave"],
    mutate: off("LeaveEndsPersonShares"),
  },
  {
    document,
    name: "Let an org vouch for someone it does not list",
    expectedRules: ["PersonShareFollowsThePerson"],
    mutate: off("CheckListedBySigner"),
  },
  {
    document,
    name: "Admit a visitor the enterprise has Removed",
    expectedRules: ["PersonShareFollowsThePerson"],
    mutate: off("CheckActiveAtAccess"),
  },
  {
    document,
    name: "Lose a person's share when they sign in as the resource org's member",
    expectedRules: ["PersonShareFollowsThePerson"],
    mutate: off("PersonShareReachesMember"),
  },
  {
    document,
    name: "Let another org's statement claim a team of A",
    expectedRules: ["TeamShareStaysWithItsOrg"],
    mutate: off("TeamIsOrgQualified"),
  },
  {
    document,
    name: "Let a read share comment and drive a turn",
    expectedRules: ["RoleRespected"],
    mutate: off("CheckRole"),
  },
  {
    document,
    name: "Charge the visitor's home org for the turn",
    expectedRules: ["ResourceOrgPays"],
    mutate: off("ChargeResourceOrg"),
  },
  {
    document,
    name: "Record a visitor's turn under the resource org's own person",
    expectedRules: ["ResourceOrgPays"],
    mutate: off("QualifyBySigner"),
  },
  {
    document,
    name: "Drop a Hidden org's member rows from the resource org's view",
    expectedRules: ["HidingKeepsShares", "PersonShareFollowsThePerson"],
    mutate: off("NeededRowsSurviveHiding"),
  },
  {
    document,
    name: "Send rows for shared people only, not for members of a shared team",
    expectedRules: ["HidingKeepsShares"],
    mutate: off("TeamNeedsCoverMembers"),
  },
  {
    document,
    name: "End shares to an org when it turns Hidden",
    expectedRules: ["HidingKeepsShares"],
    mutate: off("HidingKeepsRows"),
  },
  {
    document,
    name: "Let a visitor grant or revoke",
    expectedRules: ["NoResharing"],
    mutate: off("OnlyOwnerShares"),
  },
  {
    document,
    name: "Witness: a person's share outlives one of their orgs leaving",
    expectedRules: ["Witness"],
    mutate: witness("NoShareKeptAfterLeave"),
  },
  {
    document,
    name: "Witness: a visitor from the other sibling drives after the first left",
    expectedRules: ["Witness"],
    mutate: witness("NoVisitFromOtherSibling"),
  },
  {
    document,
    name: "Witness: the share row stays while sharing_in is Off",
    expectedRules: ["Witness"],
    mutate: witness("NoRowWhileRuleOff"),
  },
  {
    document,
    name: "Witness: a member of the resource org reads while sharing_out is Off",
    expectedRules: ["Witness"],
    mutate: witness("NoMemberAccessWhileOutOff"),
  },
  {
    document,
    name: "Witness: a view advance overtakes an admitted grant",
    expectedRules: ["Witness"],
    mutate: witness("NoGrantOvertakenByView"),
  },
  {
    document,
    name: "Witness: a visitor from a Hidden org still reads",
    expectedRules: ["Witness"],
    mutate: witness("NoAccessWhileHidden"),
  },
  {
    document,
    name: "Witness: a team member of a Hidden org still reads",
    expectedRules: ["Witness"],
    mutate: witness("NoTeamAccessWhileHidden"),
  },
  {
    document,
    name: "Witness: a Removed person is refused as a visitor",
    expectedRules: ["Witness"],
    mutate: witness("NoRemovedVisitorRefused"),
  },
  {
    document,
    name: "Witness: a team member drives through the team's share",
    expectedRules: ["Witness"],
    mutate: witness("NoTeamAccess"),
  },
  {
    document,
    name: "Witness: a share passes its end time",
    expectedRules: ["Witness"],
    mutate: witness("NoExpiredRow"),
  },
  {
    document,
    name: "Witness: a Removed person's share row stays",
    expectedRules: ["Witness"],
    mutate: witness("NoRowForRemovedPerson"),
  },
  {
    document,
    name: "Witness: a rule turned Off leaves a share with no path",
    expectedRules: ["Witness"],
    mutate: witness("NoRowWithoutPath"),
  },
  {
    document,
    name: "Witness: a grant is pending when the resource org's view passes its maximum age",
    expectedRules: ["Witness"],
    mutate: witness("NoGrantRefusedAsStale"),
  },
]
