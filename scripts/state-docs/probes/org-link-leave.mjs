const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const document = "enterprise-org-link-leave"
const off = (flag) => (spec) =>
  replaceOnce(spec, `\n${flag} == TRUE`, `\n${flag} == FALSE`)
const witness = (rule) => (spec) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${rule}`)

export const probes = [
  {
    document,
    name: "The link publishes members without binding them first",
    expectedRules: ["LeaveKeepsEveryMember"],
    mutate: off("BindUnlisted"),
  },
  {
    document,
    name: "The leave is asked without a committed publication",
    expectedRules: ["AnsweredLeaveKeepsMembers"],
    mutate: off("PublishBeforeLeave"),
  },
  {
    document,
    name: "The registry may change during the admin's leave",
    expectedRules: ["AnsweredLeaveKeepsMembers"],
    mutate: off("HoldFence"),
  },
  {
    document,
    name: "A Leaving link stops binding new members",
    expectedRules: ["LeaveKeepsEveryMember"],
    mutate: off("BindWhileLeaving"),
  },
  {
    document,
    name: "The authority finishes the leave at once",
    expectedRules: ["LeaveKeepsEveryMember"],
    mutate: off("FinishAfterMaxAge"),
  },
  {
    document,
    name: "Witness: a leave finishes",
    expectedRules: ["Witness"],
    mutate: witness("NoFinish"),
  },
  {
    document,
    name: "Witness: a leave finishes with a member",
    expectedRules: ["Witness"],
    mutate: witness("NoMemberFinish"),
  },
  {
    document,
    name: "Witness: a member the last publication did not list is kept by a bind",
    expectedRules: ["Witness"],
    mutate: witness("NoLateMember"),
  },
  {
    document,
    name: "Witness: a leave lands after its pass gave up",
    expectedRules: ["Witness"],
    mutate: witness("NoLateLeave"),
  },
  {
    document,
    name: "Witness: a bind is in flight while Leaving",
    expectedRules: ["Witness"],
    mutate: witness("NoBindWhileLeaving"),
  },
]
