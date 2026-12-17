const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "enterprise-view"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "A replayed older revision replaces the held view",
    expectedRules: ["ViewNeverGoesBack"],
    mutate: off("ApplyOnlyNewer"),
  },
  {
    document,
    name: "A view signed by the forger's key is applied",
    expectedRules: ["OnlyPinnedKeyAccepted"],
    mutate: off("CheckKey"),
  },
  {
    document,
    name: "A visitor is admitted on a view past its maximum age",
    expectedRules: ["CrossOrgNeedsFreshView"],
    mutate: off("CheckFresh"),
  },
  {
    document,
    name: "An own member is refused only because the view is old",
    expectedRules: ["OwnMembersNotCutByAge"],
    mutate: off("OwnIgnoresAge"),
  },
  {
    document,
    name: "A visitor session outlives the view that removed its org",
    expectedRules: ["RemovalAppliedSticks"],
    mutate: off("EndSessionsOnApply"),
  },
  {
    document,
    name: "A visitor session outlives the view's maximum age",
    expectedRules: ["OldViewEndsVisitors"],
    mutate: off("EndVisitorsOnAge"),
  },
  {
    document,
    name: "A newer signature of the held revision is dropped, so a stale view cannot be made fresh",
    expectedRules: ["QuietEnterpriseStaysFresh"],
    mutate: off("AcceptRefresh"),
  },
  {
    document,
    name: "Witness: the gateway applies a removal",
    expectedRules: ["Witness"],
    mutate: witness("NoRemovalApplied"),
  },
  {
    document,
    name: "Witness: the held view ages past its maximum",
    expectedRules: ["Witness"],
    mutate: witness("NoStaleView"),
  },
  {
    document,
    name: "Witness: a newer signature of the same revision is applied and refreshes the view",
    expectedRules: ["Witness"],
    mutate: witness("NoRefreshApplied"),
  },
  {
    document,
    name: "Witness: a view signed by another key is refused",
    expectedRules: ["Witness"],
    mutate: witness("NoForgeryRefused"),
  },
  {
    document,
    name: "Witness: a replayed older view is dropped",
    expectedRules: ["Witness"],
    mutate: witness("NoReplayDropped"),
  },
  {
    document,
    name: "Witness: an own member is admitted on a view past its age",
    expectedRules: ["Witness"],
    mutate: witness("NoOwnWhileStale"),
  },
  {
    document,
    name: "Witness: a visitor session ends because the view grew old",
    expectedRules: ["Witness"],
    mutate: witness("NoVisitorAgedOut"),
  },
]
