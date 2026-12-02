export const probes = [
  {
    document: "gateway-agent-sign-in-evidence",
    name: "Let an older turn's report replace a newer one",
    expectedRules: ["KeepsNewest"],
    mutate: (spec) =>
      spec.replace(
        "    /\\ evidence' = IF o.at > evidence.at",
        "    /\\ evidence' = IF TRUE",
      ),
  },
  {
    document: "gateway-agent-sign-in-evidence",
    name: "Keep saying sign in after the person signed in again",
    expectedRules: ["SignInClears"],
    mutate: (spec) =>
      spec.replace(
        'Readiness == IF evidence.kind = "refused" /\\ evidence.ver = version',
        'Readiness == IF evidence.kind = "refused"',
      ),
  },
  {
    document: "gateway-agent-sign-in-evidence",
    name: "Ignore sign-in refusals",
    expectedRules: ["RefusedUnchangedMeansNeeds"],
    mutate: (spec) =>
      spec.replace(
        'Readiness == IF evidence.kind = "refused" /\\ evidence.ver = version THEN "needs"',
        'Readiness == IF FALSE THEN "needs"',
      ),
  },
]
