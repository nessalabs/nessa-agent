const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "enterprise-person-lifecycle"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "Mint a second person for a pair that two orgs bind at once",
    expectedRules: ["OneBindingOnePerson"],
    mutate: off("CheckBound"),
  },
  {
    document,
    name: "Put a removed person back to Active",
    expectedRules: ["RemovedIsTerminal"],
    mutate: off("RemovedTerminal"),
  },
  {
    document,
    name: "Apply an older view over a newer one",
    expectedRules: ["StandingNeverGoesBack"],
    mutate: off("DropOlder"),
  },
  {
    document,
    name: "Keep sessions and vouching when a view takes the person out",
    expectedRules: ["RemovedNotAdmitted"],
    mutate: off("EndOnApply"),
  },
  {
    document,
    name: "Admit or vouch without checking standing in the view",
    expectedRules: ["RemovedNotAdmitted"],
    mutate: off("CheckStanding"),
  },
  {
    document,
    name: "Check the last enterprise admin only when the removal is asked",
    expectedRules: ["EnterpriseKeepsAnAdmin", "OrgAdminRecoverable"],
    mutate: off("RecheckAtCommit"),
  },
  {
    document,
    name: "Offer no way to appoint an admin for an org that has none",
    expectedRules: ["OrgAdminRecoverable"],
    mutate: off("AllowRecover"),
  },
  {
    document,
    name: "Allow recovery only while the org still has an admin",
    expectedRules: ["OrgAdminRecoverable"],
    mutate: off("RecoverWhenNone"),
  },
  {
    document,
    name: "Check recovery against the org's held view, not the named revision",
    expectedRules: ["OrgAdminRecoverable"],
    mutate: off("RecoverOnNamedRev"),
  },
  {
    document,
    name: "Witness: a person is removed",
    expectedRules: ["Witness"],
    mutate: witness("NoRemoval"),
  },
  {
    document,
    name: "Witness: a suspended person is put back while an org still holds the suspension",
    expectedRules: ["Witness"],
    mutate: witness("NoReinstate"),
  },
  {
    document,
    name: "Witness: both orgs resolve the same pair",
    expectedRules: ["Witness"],
    mutate: witness("NoBothBound"),
  },
  {
    document,
    name: "Witness: a lagging org still serves a person the enterprise took out",
    expectedRules: ["Witness"],
    mutate: witness("NoLaggingSession"),
  },
  {
    document,
    name: "Witness: the org's last admin is removed",
    expectedRules: ["Witness"],
    mutate: witness("NoRemovalAfterDemote"),
  },
  {
    document,
    name: "Witness: an enterprise admin is demoted",
    expectedRules: ["Witness"],
    mutate: witness("NoEDemote"),
  },
  {
    document,
    name: "Witness: an org is left with no Active admin",
    expectedRules: ["Witness"],
    mutate: witness("NoOrphanOrg"),
  },
  {
    document,
    name: "Witness: an enterprise admin recovers an org's admin",
    expectedRules: ["Witness"],
    mutate: witness("NoRecover"),
  },
  {
    document,
    name: "Witness: a request is refused at commit because it would leave no enterprise admin",
    expectedRules: ["Witness"],
    mutate: witness("NoRefusedAtCommit"),
  },
]
