const request = "gateway-issue-request"

const without = (guard) => (spec) => spec.replace(`${guard} == TRUE`, `${guard} == FALSE`)

export const probes = [
  {
    document: request,
    name: "Start the chat before looking for the stored issue",
    expectedRules: ["StoredIsFound"],
    mutate: without("LooksFirst"),
  },
  {
    document: request,
    name: "Give each try a chat of its own",
    expectedRules: ["OneChat"],
    mutate: without("SameChat"),
  },
  {
    document: request,
    name: "Take the chat away when it isn't known whether the issue was saved",
    expectedRules: ["UnsureKeepsChat"],
    mutate: without("KeepsWhenUnsure"),
  },
  {
    document: request,
    name: "Take the chat away when another try is still starting it",
    expectedRules: ["UnsureKeepsChat"],
    mutate: without("KeepsWhenBusy"),
  },
  {
    document: request,
    name: "Go on with the chat of an earlier try that was taken away",
    expectedRules: ["NoDeadStart"],
    mutate: without("SeesDeleted"),
  },
  {
    document: request,
    name: "Go on with a chat whose start broke off",
    expectedRules: ["NoBrokenLead"],
    mutate: without("SeesBroken"),
  },
]
