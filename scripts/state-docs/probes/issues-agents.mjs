// Finite safety weakenings for how a person's comment reaches an issue's lead
// thread and how the issues store takes a thread's write (nessa-agent#1540).
// The harness resolves each document through the catalog and never edits its model.
export const probes = [
  {
    document: "gateway-issue-agent-delivery",
    name: "Hand the lead on and leave the old lead's row owed to it",
    expectedRules: ["NoLostDelivery"],
    mutate: (spec) =>
      spec.replace('IF row.st \\in {"owed", "left", "dead"} /\\ row.a = old', "IF FALSE"),
  },
  {
    document: "gateway-issue-agent-delivery",
    name: "Let a turn take every pending note without asking the store",
    expectedRules: ["TakenOnlyByCheckedLead"],
    mutate: (spec) =>
      spec.replace(
        "Allowed(t) == {a \\in PendingIn(t) : open = a}",
        "Allowed(t) == PendingIn(t)",
      ),
  },
  {
    document: "gateway-issue-agent-delivery",
    name: "Move a recalled row on without retiring the old thread's note",
    expectedRules: ["NoDoubleDelivery"],
    mutate: (spec) =>
      spec.replace(
        `       ELSE /\\ note' = [note EXCEPT ![a] = IF @ = "pending" THEN "withdrawn" ELSE @]\n`,
        "       ELSE /\\ UNCHANGED note\n",
      ),
  },
  {
    document: "gateway-issue-agent-delivery",
    name: "Leave a note again under a new name after a turn took it",
    expectedRules: ["NoDoubleDelivery"],
    mutate: (spec) =>
      spec.replace(
        `note' = [note EXCEPT ![a] = IF @ = "absent" THEN "pending" ELSE @]`,
        `note' = [note EXCEPT ![a] = IF @ \\in {"absent", "taken"} THEN "pending" ELSE @]`,
      ),
  },
  {
    document: "gateway-issue-agent-delivery",
    name: "Mark a row left though it was recalled after the relay picked it",
    expectedRules: ["NoLostDelivery"],
    mutate: (spec) =>
      spec.replace(
        `IF outcome # "crash" /\\ row.st = "owed" /\\ row.a = a`,
        `IF outcome # "crash"`,
      ),
  },
  {
    document: "gateway-issue-agent-delivery",
    name: "Drop a recalled comment though a new lead is open",
    expectedRules: ["DropOnlyWithoutLead"],
    mutate: (spec) =>
      spec.replace(
        `/\\ row' = IF open # 0 THEN [st |-> "owed", a |-> open] ELSE [st |-> "dropped", a |-> a]`,
        `/\\ row' = [st |-> "dropped", a |-> a]`,
      ),
  },
  {
    document: "gateway-issue-agent-delivery",
    name: "Owe a deleted lead's recalled comment on though a note may have been left there",
    expectedRules: ["NoDoubleDelivery"],
    mutate: (spec) => spec.replace("IF ~live[asgOf[a]] /\\ tried", "IF FALSE /\\ tried"),
  },
  {
    document: "gateway-issue-agent-delivery",
    name: "Count a deleted conversation's note as delivered",
    expectedRules: ["DoneMeansTaken"],
    mutate: (spec) =>
      spec.replace(
        `IF ~live[asgOf[a]] /\\ tried\n       THEN /\\ row' = [st |-> "ended", a |-> a]`,
        `IF ~live[asgOf[a]] /\\ tried\n       THEN /\\ row' = [st |-> "done", a |-> a]`,
      ),
  },
  {
    document: "gateway-issue-agent-delivery",
    name: "Never end a lead whose conversation was deleted",
    expectedRules: ["NoLostDelivery"],
    mutate: (spec) =>
      spec.replace(
        'EndDeadLead ==\n    /\\ row.st = "dead" /\\ open = row.a',
        'EndDeadLead ==\n    /\\ FALSE /\\ row.st = "dead" /\\ open = row.a',
      ),
  },
  {
    document: "gateway-issue-agent-delivery",
    name: "Owe an expired comment to the next lead",
    expectedRules: ["ExpiredNeverReowed"],
    mutate: (spec) =>
      spec.replace(
        `ELSE IF note[a] = "expired"\n       THEN /\\ row' = [st |-> "ended", a |-> a]`,
        `ELSE IF FALSE\n       THEN /\\ row' = [st |-> "ended", a |-> a]`,
      ),
  },
  {
    document: "gateway-issue-agent-delivery",
    name: "Record a note the full conversation refused as left",
    expectedRules: ["NoLostDelivery"],
    mutate: (spec) =>
      spec.replace(
        `THEN /\\ row' = IF row.st = "owed" /\\ row.a = a THEN [st |-> "ended", a |-> a] ELSE row`,
        `THEN /\\ row' = IF row.st = "owed" /\\ row.a = a THEN [st |-> "left", a |-> a] ELSE row`,
      ),
  },
  {
    document: "gateway-issue-agent-delivery",
    name: "Never sweep a left row whose conversation was deleted",
    expectedRules: ["NoLostDelivery"],
    mutate: (spec) =>
      spec.replace(
        `    /\\ \\/ ~live[asgOf[row.a]]\n       \\/ note[row.a] \\in {"taken", "expired"}`,
        `    /\\ note[row.a] \\in {"taken", "expired"}`,
      ),
  },
  {
    document: "gateway-issue-agent-writes",
    name: "Trust the service's read and skip the check in the post's transaction",
    expectedRules: ["NoWriteOffIssue"],
    mutate: (spec) =>
      spec.replace(
        `    /\\ IF role # "none"\n       THEN posts' = posts + 1`,
        `    /\\ IF TRUE\n       THEN posts' = posts + 1`,
      ),
  },
  {
    document: "gateway-issue-agent-writes",
    name: "Take a move without checking the version it read",
    expectedRules: ["NoStaleMove"],
    mutate: (spec) =>
      spec.replace(
        'IF role = "lead" /\\ seenV = version /\\ version < MaxVersion',
        'IF role = "lead" /\\ version < MaxVersion',
      ),
  },
  {
    document: "gateway-issue-agent-writes",
    name: "Answer a written post as too large",
    expectedRules: ["CommittedIsReported"],
    mutate: (spec) =>
      spec.replace(
        'LET r == IF Wrote THEN "ok" ELSE "refused" IN',
        'LET r == IF Wrote /\\ fits THEN "ok" ELSE "refused" IN',
      ),
  },
  {
    document: "gateway-issue-agent-writes",
    name: "Append the question before its Decision is kept",
    expectedRules: ["QuestionPointsAtAsk"],
    mutate: (spec) =>
      spec.replace(
        `    /\\ call = "sent" /\\ kind = "ask" /\\ asked\n`,
        `    /\\ call = "sent" /\\ kind = "ask"\n`,
      ),
  },
  {
    document: "gateway-issue-lead-brief",
    name: "Hand the lead on and leave the old lead's brief owed",
    expectedRules: ["OwedOnlyToTheLead"],
    mutate: (spec) =>
      spec.replace(
        `    IF old # 0 /\\ b[old] = "owed" THEN [b EXCEPT ![old] = "dropped"] ELSE b`,
        "    b",
      ),
  },
  {
    document: "gateway-issue-lead-brief",
    name: "Move a spent brief to a new request without reading the conversation's record",
    expectedRules: ["OneBriefEach"],
    mutate: (spec) =>
      spec
        .replace(
          `(answer = "taken" \\/ (answer = "spent" /\\ rec[a][g]))`,
          `answer = "taken"`,
        )
        .replace(
          `answer = "spent" /\\ ~rec[a][g] /\\ g < MaxGen`,
          `answer = "spent" /\\ g < MaxGen`,
        ),
  },
  {
    document: "gateway-issue-lead-brief",
    name: "Take an interrupted or spent request as proof the turn was taken",
    expectedRules: ["SentMeansTaken"],
    mutate: (spec) =>
      spec.replace(
        `(answer = "taken" \\/ (answer = "spent" /\\ rec[a][g]))`,
        `(answer = "taken" \\/ answer = "spent")`,
      ),
  },
  {
    document: "gateway-issue-lead-brief",
    name: "Mark a busy answer sent",
    expectedRules: ["SentMeansTaken"],
    mutate: (spec) =>
      spec.replace(
        `(answer = "taken" \\/ (answer = "spent" /\\ rec[a][g]))`,
        `(answer \\in {"taken", "later"} \\/ (answer = "spent" /\\ rec[a][g]))`,
      ),
  },
  {
    document: "gateway-issue-lead-brief",
    name: "Leave a lead whose conversation is gone in place",
    expectedRules: ["GoneLeadEnds"],
    mutate: (spec) =>
      spec.replace(
        "       /\\ open' = IF open = a THEN 0 ELSE open\n       /\\ brief' = IF open = a THEN Drop(brief, a) ELSE brief\n",
        "       /\\ UNCHANGED <<open, brief>>\n",
      ),
  },
]
