const document = "sdk-save-takeover"

export const probes = [
  {
    document,
    name: "Leave an older writer's open save as it is",
    expectedRules: ["ReadableAfterTakeover"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ IF view.open\n       THEN /\\ log' = Append(log, Fact(\"complete\", view.g, view.b, view.n, 2))\n            /\\ view' = [view EXCEPT !.open = FALSE, !.p = Len(log) + 1]\n       ELSE UNCHANGED <<log, view>>",
        "  /\\ UNCHANGED <<log, view>>",
      ),
  },
  {
    document,
    name: "Replay the stream before raising the store fence",
    expectedRules: ["ReadableAfterTakeover"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ new = "down"\n  /\\ fence\' = 2\n',
        '  /\\ new = "down"\n  /\\ fence\' = fence\n',
      ),
  },
  {
    document,
    name: "Complete the cut unit along with the sealed ones",
    expectedRules: ["LineageHolds"],
    mutate: (spec) =>
      spec.replace(
        'Fact("complete", view.g, view.b, view.n, 2)',
        'Fact("complete", view.g, view.b, IF log[Len(log)].k = "partial" THEN view.n + 1 ELSE view.n, 2)',
      ),
  },
  {
    document,
    name: "Start the new save in the taken-over save's generation",
    expectedRules: ["LineageHolds"],
    mutate: (spec) => spec.replaceAll("view.g + 1, view.p", "view.g, view.p"),
  },
  {
    document,
    name: "Start the new save from the position before the takeover",
    expectedRules: ["LineageHolds"],
    mutate: (spec) =>
      spec.replace(
        "/\\ view' = [view EXCEPT !.open = FALSE, !.p = Len(log) + 1]",
        "/\\ view' = [view EXCEPT !.open = FALSE]",
      ),
  },
]
