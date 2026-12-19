const settlement = "gateway-decision-settlement"

export const probes = [
  {
    document: settlement,
    name: "Let auto-pick bind on a look that missed a pause",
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
        "CASE w = \"auto\" -> a \\in EasyAsks /\\ a \\in due /\\ a \\notin held",
        "CASE w = \"auto\" -> TRUE",
      ),
  },
  {
    document: settlement,
    name: "Keep a new ask without the summary lock while an answer is in flight",
    expectedRules: ["LockNamesThePendingAsk"],
    mutate: (spec) =>
      spec.replace(
        "Ask ==\n  /\\ ~lock\n",
        "Ask ==\n  /\\ TRUE\n",
      ),
  },
  {
    document: settlement,
    name: "Let a repair read an already decided ask as delivered again",
    expectedRules: ["OneConfirmedOutcome"],
    mutate: (spec) =>
      spec.replace(
        "/\\ ~lock /\\ st[a] = \"pending\"\n  /\\ IF delivered",
        "/\\ ~lock /\\ (st[a] = \"pending\" \\/ (st[a] = \"decided\" /\\ delivered /\\ confirmed[a] < 2))\n  /\\ IF delivered",
      ),
  },
]
