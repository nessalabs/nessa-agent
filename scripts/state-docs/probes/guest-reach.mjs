const reach = "auth-guest-reach"
const enroll = "auth-guest-enroll"

export const probes = [
  {
    document: reach,
    name: "Accept an expired statement",
    expectedRules: ["NoTeamReachAfterExpiry"],
    mutate: (spec) =>
      spec
        .replace(`Live(g) == stmt[g].has /\\ stmt[g].age < Life`, `Live(g) == stmt[g].has`)
        .replace(`IF stmt[g].has /\\ stmt[g].age + 1 < Life`, `IF stmt[g].has /\\ stmt[g].age < Life`),
  },
  {
    document: reach,
    name: "Accept a statement signed for another key's holder",
    expectedRules: ["EveReachesNothing"],
    mutate: (spec) => spec.replace(`inT |-> (Link(g) = "kai" /\\ kaiInT),`, `inT |-> kaiInT,`),
  },
  {
    document: reach,
    name: "Let guest membership read without a share",
    expectedRules: ["EveReachesNothing"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ ( (Link(g) = "kai" /\\ Covers(sk, want))\n`,
        `  /\\ ( TRUE \\/ (Link(g) = "kai" /\\ Covers(sk, want))\n`,
      ),
  },
  {
    document: reach,
    name: "Keep a statement past its life",
    expectedRules: ["NoTeamReachAfterExpiry"],
    mutate: (spec) =>
      spec.replace(
        `                ELSE NoStmt]`,
        `                ELSE IF stmt[g].has THEN [stmt[g] EXCEPT !.age = Life] ELSE NoStmt]`,
      ),
  },
  {
    document: reach,
    name: "Drive without the owner's consent to pay",
    expectedRules: ["ReachBounded", "DriveOnlyPaid"],
    mutate: (spec) => spec.replace(`  /\\ PaidWith(c, want)\n`, `  /\\ TRUE\n`),
  },
  {
    document: enroll,
    name: "Enroll a key no share might reach",
    expectedRules: ["EveReachesNothing"],
    mutate: (spec) =>
      spec
        .replace(`  /\\ linked /\\ serving /\\ ~cred[g] /\\ MightReach(Person(g))`, `  /\\ linked /\\ serving /\\ ~cred[g]`)
        .replace(`Reads(g) == linked /\\ cred[g] /\\ link[g] = "kai" /\\ (shareK \\/ shareT)`, `Reads(g) == linked /\\ cred[g] /\\ (shareK \\/ shareT)`),
  },
  {
    document: enroll,
    name: "Let the relay serve an unlinked gateway",
    expectedRules: ["RelayServesOnlyRegistered"],
    mutate: (spec) => spec.replace(`  /\\ ~serving /\\ linked /\\ serving' = TRUE`, `  /\\ ~serving /\\ serving' = TRUE`),
  },
  {
    document: enroll,
    name: "Link a key to a person other than the one O signed for",
    expectedRules: ["LinkMatchesStatement", "EveReachesNothing"],
    mutate: (spec) => spec.replace(`  /\\ link' = [link EXCEPT ![g] = Person(g)]`, `  /\\ link' = [link EXCEPT ![g] = "kai"]`),
  },
  {
    document: enroll,
    name: "Keep guests when the owner unlinks",
    expectedRules: ["NoGuestUnlinked"],
    mutate: (spec) =>
      spec
        .replace(`  /\\ cred' = [g \\in Keys |-> FALSE] /\\ link' = [g \\in Keys |-> "none"]\n  /\\ UNCHANGED <<shareK, shareT, relayBad>>`, `  /\\ UNCHANGED <<shareK, shareT, relayBad, cred, link>>`),
  },
]
