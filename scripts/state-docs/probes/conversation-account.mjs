const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const flip = (spec, flag, from, to) =>
  replaceOnce(spec, `\n${flag} == ${from}`, `\n${flag} == ${to}`)

const witness = (spec, claim) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

const document = "gateway-conversation-account"

export const probes = [
  {
    document,
    name: "Accept a switch while a turn runs",
    expectedRules: ["SwitchOnlyBetweenTurns"],
    mutate: (spec) => flip(spec, "IdleOnly", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Write a second switch while one is pending",
    expectedRules: ["AtMostOnePending"],
    mutate: (spec) => flip(spec, "OnePending", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Settle the pending switch on any opening's answer, whatever version it names",
    expectedRules: ["StaleAnswerDropped"],
    mutate: (spec) => flip(spec, "CheckVersion", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Start an opening without asking whether its account is there and signed in",
    expectedRules: ["OpensOnlyOnReadyAccount", "NoLeaseOnGoneAccount"],
    mutate: (spec) => flip(spec, "AdmitChecksAccount", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Open the chat's agent for a read or a resume without going through the admission",
    expectedRules: ["OpensOnlyOnReadyAccount", "NoLeaseOnGoneAccount"],
    mutate: (spec) => flip(spec, "ReadUsesAdmission", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Erase a deleted chat's native session without going through the admission",
    expectedRules: ["OpensOnlyOnReadyAccount", "NoLeaseOnGoneAccount"],
    mutate: (spec) => flip(spec, "EraserUsesAdmission", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Run a turn on another signed-in account when the chat's own cannot run",
    expectedRules: ["TurnRunsOnCommittedAccount", "ScheduledFollowsAccount"],
    mutate: (spec) => flip(spec, "Fallback", "FALSE", "TRUE"),
  },
  {
    document,
    name: "Move the chat to another signed-in account when a usage limit is hit",
    expectedRules: ["OnlyPersonChangesAccount"],
    mutate: (spec) => flip(spec, "PersonPicks", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Leave the old account's scheduled continuation in place when a switch applies",
    expectedRules: ["ScheduledFollowsAccount"],
    mutate: (spec) => flip(spec, "SwitchCancelsScheduled", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Keep the old agent's account when the chat's agent changes",
    expectedRules: ["AccountOfChatAgent"],
    mutate: (spec) => flip(spec, "FollowsAgent", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Let a group chat take a person's own account",
    expectedRules: ["AccountOwnedByChatOwner"],
    mutate: (spec) => flip(spec, "OwnerCheck", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Make a fork on the default account when the source chat's account is gone",
    expectedRules: ["ForkKeepsSourceAccount"],
    mutate: (spec) => flip(spec, "ForkRefusesGone", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Clear the kept words when a switch's opening is refused or given up",
    expectedRules: ["WordsKeptUntilSentOrCancelled"],
    mutate: (spec) => flip(spec, "KeepWords", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Witness: a switch applies between turns and the next turn runs on the new account",
    expectedRules: ["Witness"],
    mutate: (spec) => witness(spec, '~(committedVer > 0 /\\ turn = "running")'),
  },
  {
    document,
    name: "Witness: a switch from the composer after a limit cancels the scheduled continuation, and the next turn runs on the new account",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(spec, '~(sched = "cancelled" /\\ turn = "running" /\\ runOn # schedAcct)'),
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
  {
    document,
    name: "Witness: an account signs out while a turn runs on it, and the turn runs on",
    expectedRules: ["Witness"],
    mutate: (spec) => witness(spec, '~(turn = "running" /\\ acct[runOn] = "signedOut")'),
  },
  {
    document,
    name: "Witness: a refused send keeps its words in a chat whose switch was not applied",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(spec, '~(held /\\ \\E v \\in Vers : status[v] = "notApplied")'),
  },
  {
    document,
    name: "Witness: a change of agent lands the chat on that agent's default account",
    expectedRules: ["Witness"],
    mutate: (spec) => witness(spec, '~(agent = "g2" /\\ committed = "b1")'),
  },
  {
    document,
    name: "Witness: a fork of a chat whose account is gone is refused",
    expectedRules: ["Witness"],
    mutate: (spec) => witness(spec, '~(forkSrc # None /\\ forkAcct = None)'),
  },
  {
    document,
    name: "Witness: a removal completes once nothing runs on the account, and the deleted chat is erased",
    expectedRules: ["Witness"],
    mutate: (spec) => witness(spec, '~(\\E a \\in Accounts : acct[a] = "gone") /\\ chat # "erased"'),
  },
]
