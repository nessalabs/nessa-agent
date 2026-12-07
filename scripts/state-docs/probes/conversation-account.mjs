const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const witness = (spec, claim) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

const document = "gateway-conversation-account"

export const probes = [
  {
    document,
    name: "Accept a switch while a turn runs",
    expectedRules: ["SwitchOnlyBetweenTurns"],
    mutate: (spec) => replaceOnce(spec, "\nIdleOnly == TRUE", "\nIdleOnly == FALSE"),
  },
  {
    document,
    name: "Write a second switch while one is pending",
    expectedRules: ["AtMostOnePending"],
    mutate: (spec) => replaceOnce(spec, "\nOnePending == TRUE", "\nOnePending == FALSE"),
  },
  {
    document,
    name: "Settle the pending switch on any opening's answer, whatever version it names",
    expectedRules: ["StaleAnswerDropped"],
    mutate: (spec) => replaceOnce(spec, "\nCheckVersion == TRUE", "\nCheckVersion == FALSE"),
  },
  {
    document,
    name: "Launch a turn without asking whether its account is there and signed in",
    expectedRules: ["NeverRunsUnavailable"],
    mutate: (spec) =>
      replaceOnce(spec, "\nAdmitChecksAccount == TRUE", "\nAdmitChecksAccount == FALSE"),
  },
  {
    document,
    name: "Run a turn on another signed-in account when the chat's own cannot run",
    expectedRules: ["TurnRunsOnCommittedAccount", "ScheduledFollowsAccount"],
    mutate: (spec) => replaceOnce(spec, "\nFallback == FALSE", "\nFallback == TRUE"),
  },
  {
    document,
    name: "Move the chat to another signed-in account when a usage limit is hit",
    expectedRules: ["OnlyPersonChangesAccount"],
    mutate: (spec) => replaceOnce(spec, "\nPersonPicks == TRUE", "\nPersonPicks == FALSE"),
  },
  {
    document,
    name: "Leave the old account's scheduled continuation in place when a switch applies",
    expectedRules: ["ScheduledFollowsAccount"],
    mutate: (spec) =>
      replaceOnce(spec, "\nSwitchCancelsScheduled == TRUE", "\nSwitchCancelsScheduled == FALSE"),
  },
  {
    document,
    name: "Witness: a switch applies between turns and the next turn runs on the new account",
    expectedRules: ["Witness"],
    mutate: (spec) => witness(spec, '~(committedVer > 0 /\\ turn = "running")'),
  },
  {
    document,
    name: "Witness: Continue with the other account after a limit moves the chat and cancels the scheduled continuation",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        '~(resend /\\ sched = "cancelled" /\\ status[ver] = "applied" /\\ committed # schedAcct)',
      ),
  },
  {
    document,
    name: "Witness: an older switch's opening is still out when a newer switch applies",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        '~(\\E v \\in inflight : status[v] = "notApplied" /\\ \\E w \\in Vers : w > v /\\ status[w] = "applied")',
      ),
  },
]
