const document = "vault-code-follows"
const expectedRules = ["AccountFollowsTheCode"]

export const probes = [
  {
    document,
    name: "Save a new code without the mark",
    expectedRules,
    mutate: (spec) =>
      spec.replace("made + 1 /\\ relock' = TRUE", "made + 1 /\\ relock' = relock"),
  },
  {
    document,
    name: "Clear the mark for an answer about an older code",
    expectedRules,
    mutate: (spec) =>
      spec.replace("relock' = (relock /\\ answer # sealedTo)", "relock' = FALSE"),
  },
  {
    document,
    name: "Clear the mark when the person's code is taken from the account",
    expectedRules,
    mutate: (spec) =>
      spec.replace(
        "  /\\ sealedTo' = account\n  /\\ UNCHANGED <<relock, account,",
        "  /\\ sealedTo' = account /\\ relock' = FALSE\n  /\\ UNCHANGED <<account,",
      ),
  },
  {
    document,
    name: "Take a late request over a newer one",
    expectedRules,
    mutate: (spec) =>
      spec.replace(
        "/\\ account' = asked /\\ asked' = None /\\ late' = None",
        "/\\ account' = asked /\\ asked' = None /\\ late' = late",
      ),
  },
]
