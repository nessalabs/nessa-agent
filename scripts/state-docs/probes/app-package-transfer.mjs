const document = "gateway-app-package-transfer"

export const probes = [
  {
    document,
    name: "Complete a transfer without checking its digest",
    expectedRules: ["CompleteIsWhole"],
    mutate: (spec) => spec.replace("IF n = Parts /\\ b", "IF FALSE"),
  },
  {
    document,
    name: "Answer a transfer to someone other than its owner",
    expectedRules: ["NoBreach"],
    mutate: (spec) =>
      spec.replace(
        'Usable(o, t) == st[t] = "complete" /\\ own[t] = o',
        'Usable(o, t) == st[t] = "complete"',
      ),
  },
  {
    document,
    name: "Use a transfer still receiving",
    expectedRules: ["NoBreach"],
    mutate: (spec) =>
      spec.replace(
        'Usable(o, t) == st[t] = "complete" /\\ own[t] = o',
        'Usable(o, t) == st[t] # "none" /\\ own[t] = o',
      ),
  },
  {
    document,
    name: "Begin past the room the gateway keeps",
    expectedRules: ["WithinRoom"],
    mutate: (spec) =>
      spec.replace(
        '    /\\ st[t] = "none"\n    /\\ Cardinality(Open) < Room\n    /\\ st\' = [st EXCEPT ![t] = "receiving"]',
        '    /\\ st[t] = "none"\n    /\\ st\' = [st EXCEPT ![t] = "receiving"]',
      ),
  },
  {
    document,
    name: "Install held bytes without comparing the reviewed digest",
    expectedRules: ["OnlyReviewedInstalled"],
    mutate: (spec) =>
      spec.replace('Verified(t) == content[t] = "reviewed"', "Verified(t) == TRUE"),
  },
  {
    document,
    name: "Keep a transfer held after its one use",
    expectedRules: ["UsedOnce"],
    mutate: (spec) =>
      spec.replace(
        "    /\\ uses' = [uses EXCEPT ![t] = 1]\n    /\\ Ended(t)",
        "    /\\ uses' = [uses EXCEPT ![t] = 1]\n    /\\ UNCHANGED <<st, own, got, bad, content>>",
      ),
  },
]
