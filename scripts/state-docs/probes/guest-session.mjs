const session = "auth-guest-session"
const settle = "auth-guest-settle"

export const probes = [
  {
    document: session,
    name: "Accept a statement another organization's key signed",
    expectedRules: ["EveReachesNothing"],
    mutate: (spec) => spec.replace(`  /\\ s.signer = "X"\n`, `  /\\ TRUE\n`),
  },
  {
    document: session,
    name: "Accept a statement for another key",
    expectedRules: ["EveReachesNothing"],
    mutate: (spec) => spec.replace(`  /\\ s.key = g\n`, `  /\\ TRUE\n`),
  },
  {
    document: session,
    name: "Accept an expired statement",
    expectedRules: ["NoSessionPastExpiry"],
    mutate: (spec) =>
      spec.replace(`  /\\ s.age < Life\n  /\\ (~sess`, `  /\\ TRUE\n  /\\ (~sess`),
  },
  {
    document: session,
    name: "Let O sign for someone who left the organization",
    expectedRules: ["ReachBounded"],
    mutate: (spec) =>
      spec.replace(
        `SignKai ==\n  /\\ kaiActive\n  /\\ sigK' = [has |-> TRUE, signer |-> "X", key |-> "gK", person |-> "kai",\n              inT |-> kaiInT, active |-> TRUE, age |-> 0]`,
        `SignKai ==\n  /\\ TRUE\n  /\\ sigK' = [has |-> TRUE, signer |-> "X", key |-> "gK", person |-> "kai",\n              inT |-> kaiInT, active |-> TRUE, age |-> 0]`,
      ),
  },
  {
    document: session,
    name: "Let guest membership read without a share",
    expectedRules: ["EveReachesNothing"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ ( (sess[g].person = "kai" /\\ Covers(sk, want))\n`,
        `  /\\ ( TRUE \\/ (sess[g].person = "kai" /\\ Covers(sk, want))\n`,
      ),
  },
  {
    document: settle,
    name: "Take a newer statement without settling",
    expectedRules: ["TurnRestsOnLiveReach"],
    mutate: (spec) =>
      spec.replace(
        `       /\\ turn' = (turn /\\ (g # "gK" \\/`,
        `       /\\ turn' = (turn /\\ (TRUE \\/`,
      ),
  },
  {
    document: settle,
    name: "Let a turn outlive its statement's expiry",
    expectedRules: ["TurnRestsOnLiveReach"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ turn' = (turn /\\ linked /\\ sess'["gK"].has /\\ sess'["gK"].active`,
        `  /\\ turn' = (turn /\\ (TRUE \\/ sess'["gK"].has) /\\ linked`,
      ),
  },
  {
    document: settle,
    name: "Keep the organization's shares when unlinking",
    expectedRules: ["OrgSharesGoneWhenUnlinked"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ shareK' = "none" /\\ shareT' = "none"\n  /\\ sess'`,
        `  /\\ UNCHANGED <<shareK, shareT>>\n  /\\ sess'`,
      ),
  },
  {
    document: settle,
    name: "Let a share change leave a turn running",
    expectedRules: ["TurnRestsOnLiveReach"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ turn' = (turn /\\ DecideWith(r, shareT, "gK", "drive"))`,
        `  /\\ turn' = turn`,
      ),
  },
]
