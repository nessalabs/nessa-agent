const grants = "gateway-directory-grants"

export const probes = [
  {
    document: grants,
    name: "Treat a revoked subject as one that never held a grant",
    expectedRules: ["RevokedStaysConstrained"],
    mutate: (spec) =>
      spec.replace(
        `grant = "Live" /\\ grant' = "Revoked"`,
        `grant = "Live" /\\ grant' = "None"`,
      ),
  },
  {
    document: grants,
    name: "Let the peer answer the write review, and count any answer as approval",
    expectedRules: ["WriteApprovedByOwner"],
    mutate: (spec) =>
      spec
        .replace("PeerMayAnswer == FALSE", "PeerMayAnswer == TRUE")
        .replace(`within /\\ approver = "owner"`, `within /\\ approver # "none"`),
  },
  {
    document: grants,
    name: "Act on a decision whose record could not be written",
    expectedRules: ["EffectRecorded"],
    mutate: (spec) =>
      spec.replace(
        `audit' = "Pending" /\\ decision' = "Deny"`,
        `audit' = "Pending" /\\ decision' = (IF Cedar THEN "Allow" ELSE "Deny")`,
      ),
  },
  {
    document: grants,
    name: "Decide without the read guard, so a revoke lands before the effect",
    expectedRules: ["FileEffectUnderLiveGrant"],
    mutate: (spec) =>
      spec.replace(
        `Revoke == /\\ ~held /\\ grant = "Live"`,
        `Revoke == /\\ grant = "Live"`,
      ),
  },
  {
    document: grants,
    name: "Open by the walked path instead of the held handle",
    expectedRules: ["EffectInside"],
    mutate: (spec) =>
      spec.replace(`IF within \\/ kind \\in {"Native", "Exec"}`, "IF TRUE"),
  },
  {
    document: grants,
    name: "Admit exec without a sandbox boundary",
    expectedRules: ["NoExecOrNativeWhenConstrained"],
    mutate: (spec) => spec.replace("Boundary == FALSE", "Boundary == TRUE"),
  },
]
