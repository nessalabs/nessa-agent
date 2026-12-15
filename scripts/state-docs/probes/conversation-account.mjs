const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const flip = (spec, flag, from, to) =>
  replaceOnce(spec, `\n${flag} == ${from}`, `\n${flag} == ${to}`)

const witness = (spec, claim) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

const narrow = (spec, from, extra) => replaceOnce(spec, from, `${from} /\\ ${extra}`)

const profileOnly = (spec) =>
  narrow(
    spec,
    "Switch(g, b) ==\n  /\\ <<g, AccountFor(owner, g, b)>> # <<agent, committed>>",
    "g = agent",
  )

const document = "gateway-conversation-account"

export const probes = [
  {
    document,
    name: "Let account_for keep a person's own account for a group owner",
    expectedRules: ["AccountOwnedByChatOwner"],
    mutate: (spec) => flip(spec, "RuleChecksOwner", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Let account_for keep a requested account of another agent",
    expectedRules: ["AccountOfChatAgent"],
    mutate: (spec) => flip(spec, "RuleChecksAgent", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Let account_for keep a requested account that is removing or gone",
    expectedRules: ["RulePicksActiveAccount"],
    mutate: (spec) => flip(spec, "RuleChecksActive", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Transfer the chat to a group without rebinding its account",
    expectedRules: ["AccountOwnedByChatOwner"],
    mutate: (spec) => flip(spec, "TransferRebinds", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Let an owner transfer that keeps the account go through while a turn runs",
    expectedRules: ["TransferOnlyWhenIdle"],
    mutate: (spec) =>
      narrow(
        flip(spec, "TransferWhenIdle", "TRUE", "FALSE"),
        "Switch(g, b) ==\n  /\\ <<g, AccountFor(owner, g, b)>> # <<agent, committed>>",
        "FALSE",
      ),
  },
  {
    document,
    name: "Give up a transfer's rebind like a switch the person asked for",
    expectedRules: ["AccountOwnedByChatOwner"],
    mutate: (spec) => flip(spec, "RebindRetries", "TRUE", "FALSE"),
  },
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
    name: "Give up a switch while its opening is still in flight, write a second switch, then let the first opening save its handoff",
    expectedRules: ["AccountAgreesWithHistory"],
    mutate: (spec) =>
      narrow(
        flip(spec, "StopFirst", "TRUE", "FALSE"),
        "Land(v) ==\n  /\\ v \\in inflight",
        '(status[v] = "notApplied" => ver = 2)',
      ),
  },
  {
    document,
    name: "Start an opening without asking whether its account is there and signed in",
    expectedRules: ["OpensOnlyWhenAdmitted", "NoLeaseOnGoneAccount"],
    mutate: (spec) => flip(spec, "AdmitChecksAccount", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Open the chat's agent for a read or a resume without going through the admission",
    expectedRules: ["OpensOnlyWhenAdmitted", "NoLeaseOnGoneAccount"],
    mutate: (spec) => flip(spec, "ReadUsesAdmission", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Erase a deleted chat's native session without going through the admission",
    expectedRules: ["OpensOnlyWhenAdmitted", "NoLeaseOnGoneAccount"],
    mutate: (spec) => flip(spec, "EraserUsesAdmission", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Admit the eraser only while the account is signed in",
    expectedRules: ["DeletionNeverStuck"],
    mutate: (spec) => flip(spec, "EraserNeedsRowOnly", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Keep a deleted chat on a removed account waiting for an eraser",
    expectedRules: ["DeletionNeverStuck"],
    mutate: (spec) => flip(spec, "GoneSettles", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Admit a send, then launch it in a later step a suspension can come between",
    expectedRules: ["OpensOnlyWhenAdmitted", "NoLeaseOnGoneAccount"],
    mutate: (spec) => flip(spec, "OneLock", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Run a turn on another signed-in account when the chat's own cannot run",
    expectedRules: ["TurnRunsOnCommittedAccount"],
    mutate: (spec) => flip(spec, "NoFallback", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Move the chat to another signed-in account when a usage limit is hit",
    expectedRules: ["OnlyJournalChangesAccount", "AccountAgreesWithHistory"],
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
    name: "Make a fork on the rule's fallback when it does not keep the source chat's account",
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
    name: "Witness: a switch is given up after its opening stopped, and a newer switch applies",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(spec, '~(status[1] = "notApplied" /\\ status[2] = "applied")'),
  },
  {
    document,
    name: "Witness: a chat moves from a person to a group, its account is rebound to the default, and the next turn runs there",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        '~(moves = 1 /\\ owner = "group" /\\ born = "a2" /\\ committed = "a1" /\\ turn = "running")',
      ),
  },
  {
    document,
    name: "Witness: a chat moves to a group and back to the person, staying on the default account",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        '~(moves = 2 /\\ owner = "person" /\\ born = "a2" /\\ committed = "a1")',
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
    mutate: (spec) => witness(profileOnly(spec), '~(agent = "g2" /\\ committed = "b1")'),
  },
  {
    document,
    name: "Witness: a group chat changes agent twice and lands on each agent's default account",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        profileOnly(spec),
        '~(owner = "group" /\\ moves = 0 /\\ status[1] = "applied" /\\ status[2] = "applied" /\\ agent = "g1" /\\ committed = "a1")',
      ),
  },
  {
    document,
    name: "Witness: a change of agent after a usage limit cancels the scheduled continuation",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        profileOnly(spec),
        '~(sched = "cancelled" /\\ agent = "g2" /\\ AgentOf[schedAcct] = "g1")',
      ),
  },
  {
    document,
    name: "Witness: a fork of a chat whose account is gone is refused",
    expectedRules: ["Witness"],
    mutate: (spec) => witness(spec, "~(forkSrc # None /\\ forkAcct = None)"),
  },
  {
    document,
    name: "Witness: a deleted chat on a signed-out account is erased",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        narrow(spec, 'SignOut(a) ==\n  /\\ acct[a] = "ready"', 'chat = "live"'),
        '~(chat = "erased" /\\ acct[committed] = "signedOut")',
      ),
  },
  {
    document,
    name: "Witness: a deleted chat on a removed account settles as erased",
    expectedRules: ["Witness"],
    mutate: (spec) => witness(spec, '~(chat = "erased" /\\ acct[committed] = "gone")'),
  },
  {
    document,
    name: "Witness: a removal suspends the chat's idle harness and completes",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        narrow(spec, "Remove(a) ==\n  /\\ a \\in Personal /\\ Active(a)", "warm"),
        '~(acct["a2"] = "gone" /\\ committed = "a2" /\\ chat = "live" /\\ ver = 0)',
      ),
  },
  {
    document,
    name: "Attach and save a switch handoff without verifying the prepared agent's approval mode matches target_mode",
    expectedRules: ["SwitchModeIsTheRowsMode"],
    mutate: (spec) => flip(spec, "VerifyBeforeAttach", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Allow public switchAgent to admit a same-agent switch",
    expectedRules: ["SameAgentSwitchOnlyBySetModel"],
    mutate: (spec) => flip(spec, "OriginChecked", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Require the initiator's selection lock before settling a saved switch",
    expectedRules: ["SettlementNeedsNoInitiator"],
    mutate: (spec) => flip(spec, "SettleLockFree", "TRUE", "FALSE"),
  },
  {
    document,
    name: "Release the selection lock between a refused live change and T-fallback",
    expectedRules: ["NoAdmissionBetweenFailureAndHandoff"],
    mutate: (spec) => flip(spec, "HoldThroughFallback", "TRUE", "FALSE"),
  },
]
