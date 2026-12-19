const settlement = "gateway-decision-settlement"

export const probes = [
  {
    document: settlement,
    name: "Let auto-pick bind on a check it made before taking the summary lock",
    expectedRules: ["OneWriterAtATime"],
    mutate: (spec) =>
      spec.replace(
        "Bind(w, a, k) ==\n  /\\ ~lock\n  /\\ Allowed(w, a, k)\n",
        'Bind(w, a, k) ==\n  /\\ (w = "auto" \\/ ~lock)\n  /\\ (IF w = "auto" THEN k = "decided" /\\ st[a] \\in Live /\\ a = newest /\\ a \\in EasyAsks /\\ a \\in due /\\ a \\notin held /\\ by[a] # "auto" ELSE Allowed(w, a, k))\n',
      ),
  },
  {
    document: settlement,
    name: "Let auto-pick answer a choice that is hard to undo",
    expectedRules: ["AutoPickOnlyWhenAllowed"],
    mutate: (spec) =>
      spec.replace(
        'CASE w = "auto" -> a \\in EasyAsks /\\ a \\in due /\\ a \\notin held',
        'CASE w = "auto" -> a \\in due /\\ a \\notin held',
      ),
  },
  {
    document: settlement,
    name: "Let auto-pick answer an ask the person paused",
    expectedRules: ["AutoPickOnlyWhenAllowed"],
    mutate: (spec) =>
      spec.replace(
        "a \\in EasyAsks /\\ a \\in due /\\ a \\notin held\n",
        "a \\in EasyAsks /\\ a \\in due\n",
      ),
  },
  {
    document: settlement,
    name: "Drop auto-pick's conditions from the policy",
    expectedRules: ["AutoPickOnlyWhenAllowed"],
    mutate: (spec) =>
      spec.replace(
        'CASE w = "auto" -> a \\in EasyAsks /\\ a \\in due /\\ a \\notin held',
        'CASE w = "auto" -> TRUE',
      ),
  },
  {
    document: settlement,
    name: "Keep a new ask without the summary lock while an answer is in flight",
    expectedRules: ["LockNamesThePendingAsk"],
    mutate: (spec) => spec.replace("Ask ==\n  /\\ ~lock\n", "Ask ==\n  /\\ TRUE\n"),
  },
  {
    document: settlement,
    name: "Let a repair read an already decided ask as delivered again",
    expectedRules: ["OneConfirmedOutcome"],
    mutate: (spec) =>
      spec.replace(
        '/\\ ~lock /\\ st[a] = "pending"\n  /\\ IF delivered',
        '/\\ ~lock /\\ (st[a] = "pending" \\/ (st[a] = "decided" /\\ delivered /\\ confirmed[a] < 2))\n  /\\ IF delivered',
      ),
  },
  {
    document: settlement,
    name: "Let a typed chat message send an ask back, not only the pill's Rethink",
    expectedRules: ["ReturnedOnlyByThePill"],
    mutate: (spec) =>
      spec.replace(
        '(k = "returned" => w = "pill")',
        '(k = "returned" => w \\in {"pill", "chat"})',
      ),
  },
]
