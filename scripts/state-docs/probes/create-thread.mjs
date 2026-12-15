export const probes = [
  {
    document: "gateway-create-thread-first-message",
    name: "Send the first message before the thread is made",
    expectedRules: ["NoMessageWithoutThread"],
    mutate: (spec) =>
      spec.replace(
        `Next ==\n    \\/ Crash\n`,
        `Next ==\n    \\/ (~made /\\ hist = <<>> /\\ hist' = <<"first">> /\\ pc' = [c \\in Calls |-> "done"] /\\ UNCHANGED <<text, gen, sub, answer, made, sreq, stext, rec, faults, crashes, retries, lie, laterTurn>>)\n    \\/ Crash\n`,
      ),
  },
  {
    document: "gateway-create-thread-first-message",
    name: "Move a spent send to the next generation without reading the thread's history",
    expectedRules: ["FirstMessageOnce"],
    mutate: (spec) =>
      spec.replace(
        `out == IF sub[c] = "taken" \\/ (sub[c] = "spent" /\\ rec[g]) THEN "sent"`,
        `out == IF sub[c] = "taken" THEN "sent"`,
      ),
  },
  {
    document: "gateway-create-thread-first-message",
    name: "Take a spent send as proof the first message was sent",
    expectedRules: ["TruthfulAnswer"],
    mutate: (spec) =>
      spec.replace(
        `out == IF sub[c] = "taken" \\/ (sub[c] = "spent" /\\ rec[g]) THEN "sent"`,
        `out == IF sub[c] \\in {"taken", "spent"} THEN "sent"`,
      ),
  },
  {
    document: "gateway-create-thread-first-message",
    name: "Answer a different text under the same request from the first one",
    expectedRules: ["TruthfulAnswer"],
    mutate: (spec) =>
      spec.replace(`       THEN IF stext[g] # text[c]\n`, `       THEN IF FALSE\n`),
  },
  {
    document: "gateway-create-thread-first-message",
    name: "Start each retry at a fresh generation instead of the first",
    expectedRules: ["FirstMessageOnce"],
    mutate: (spec) =>
      spec.replace(
        `    /\\ gen' = [gen EXCEPT ![c] = 0]\n    /\\ IF made`,
        `    /\\ gen' = [gen EXCEPT ![c] = IF retries[c] > 0 THEN MaxGen ELSE 0]\n    /\\ IF made`,
      ),
  },
  {
    document: "gateway-create-thread-first-message",
    name: "Answer sent before the send is settled",
    expectedRules: ["FirstComesBeforeTheCallersNext"],
    mutate: (spec) =>
      spec.replace(
        `    /\\ pc[c] = "done" /\\ answer[c] = "sent"\n`,
        `    /\\ pc[c] = "answered" /\\ sub[c] = "later"\n`,
      ),
  },
  {
    document: "gateway-create-thread-first-message",
    name: "Answer a conflict from this generation's request alone",
    expectedRules: ["TruthfulAnswer"],
    mutate: (spec) =>
      spec.replace(
        `IF OnRecord THEN "conflictSent" ELSE "conflictNotSent"`,
        `IF rec[g] THEN "conflictSent" ELSE "conflictNotSent"`,
      ),
  },
  {
    document: "gateway-create-thread-first-message",
    name: "Answer a retry from a later turn without reading the thread's history",
    expectedRules: ["TruthfulAnswer"],
    mutate: (spec) =>
      spec.replace(
        `IF OnRecord THEN "earlierSent" ELSE "earlierNotSent"`,
        `"earlierNotSent"`,
      ),
  },
  {
    document: "gateway-create-thread-access",
    name: "Make the thread at the asked access without asking the policy",
    expectedRules: ["NeverAboveTheCaller"],
    mutate: (spec) =>
      spec.replace(
        `    /\\ IF ~made /\\ want # NoAccess /\\ want > pmode\n`,
        `    /\\ IF FALSE\n`,
      ),
  },
  {
    document: "gateway-create-thread-access",
    name: "Ask the policy again on a retry of a thread already made",
    expectedRules: ["RefusalMeansNoThread"],
    mutate: (spec) =>
      spec.replace(
        `    /\\ IF ~made /\\ want # NoAccess /\\ want > pmode\n`,
        `    /\\ IF want # NoAccess /\\ want > pmode\n`,
      ),
  },
  {
    document: "gateway-create-thread-access",
    name: "Start a thread with no asked access at the asking chat's access outside a channel",
    expectedRules: ["DefaultAccessUnchanged"],
    mutate: (spec) =>
      spec.replace(`THEN (IF chan THEN readMode[c] ELSE Ask)`, `THEN readMode[c]`),
  },
  {
    document: "gateway-create-thread-access",
    name: "Let a retry remake the thread at the access read now",
    expectedRules: ["AskedAccessKept"],
    mutate: (spec) =>
      spec.replace(
        `            /\\ acc' = Chosen(c)\n`,
        `            /\\ acc' = IF want = NoAccess THEN Chosen(c) ELSE readMode[c]\n`,
      ),
  },
]
