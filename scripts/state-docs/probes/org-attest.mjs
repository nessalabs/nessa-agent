const page = "auth-org-attest"

export const probes = [
  {
    document: page,
    name: "Register a gateway without its possession proof",
    expectedRules: ["SignsOnlyWhereOwnerOffered"],
    mutate: (spec) => spec.replace(`  /\\ Proved(p, at)\n`, `  /\\ TRUE\n`),
  },
  {
    document: page,
    name: "Register a gateway with a proof made long ago for its previous holder",
    expectedRules: ["SignsOnlyWhereOwnerOffered"],
    mutate: (spec) => spec.replace(`  /\\ Fresh(at)\n`, `  /\\ TRUE\n`),
  },
  {
    document: page,
    name: "Sign for a member no offer reaches",
    expectedRules: ["SignsOnlyWhereOwnerOffered"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ \\E o \\in offers : o.from = reg /\\ Reaches(o.to, p)\n`,
        `  /\\ TRUE\n`,
      ),
  },
  {
    document: page,
    name: "Sign for someone who left the organization",
    expectedRules: ["SignsOnlyWhereOwnerOffered"],
    mutate: (spec) =>
      spec.replace(`SignFor(p) ==\n  /\\ Active(p)\n`, `SignFor(p) ==\n  /\\ TRUE\n`),
  },
  {
    document: page,
    name: "Keep and honour an offer from someone who does not hold the registration",
    expectedRules: ["SignsOnlyWhereOwnerOffered"],
    mutate: (spec) =>
      spec
        .replace(`  /\\ reg = o.from\n  /\\ offers'`, `  /\\ TRUE\n  /\\ offers'`)
        .replace(`o.from = reg /\\ Reaches(o.to, p)`, `Reaches(o.to, p)`),
  },
  {
    document: page,
    name: "Serve without proving the gateway key",
    expectedRules: ["RelayServesOnlyRegisteredKey"],
    mutate: (spec) => spec.replace(`  /\\ CanSignK(who)\n`, `  /\\ TRUE\n`),
  },
  {
    document: page,
    name: "Serve without a registration",
    expectedRules: ["RelayServesOnlyRegisteredKey"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ CanSignK(who)\n  /\\ reg # "none"\n`,
        `  /\\ CanSignK(who)\n  /\\ TRUE\n`,
      ),
  },
  {
    document: page,
    name: "Join a reader whose own key the statement does not name",
    expectedRules: ["JoinsOnlyWithOwnStatement", "EveNeverReachesP"],
    mutate: (spec) =>
      spec.replace(`  /\\ GuestsGetKey(s) = GuestsGetKey(r)\n`, `  /\\ TRUE\n`),
  },
]
