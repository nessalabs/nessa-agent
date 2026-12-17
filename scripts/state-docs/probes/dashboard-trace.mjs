const page = "desktop-workspace-dashboard-trace"

export const probes = [
  {
    document: page,
    name: "Follow pushes the trace already in front",
    expectedRules: ["NoRepeat"],
    mutate: (spec) =>
      spec.replace(
        'ELSE IF Top = t THEN Settle(shown, full, "follow")',
        'ELSE IF FALSE THEN Settle(shown, full, "follow")',
      ),
  },
  {
    document: page,
    name: "Settle keeps full size when nothing is shown",
    expectedRules: ["NeverFullEmpty"],
    mutate: (spec) => spec.replace("  /\\ full' = (f /\\ Len(s) > 0)", "  /\\ full' = f"),
  },
  {
    document: page,
    name: "A replaced file keeps every trace",
    expectedRules: ["ShownExist"],
    mutate: (spec) =>
      spec.replace(
        "IF s[i] \\in p /\\ ~(Len(k) > 0 /\\ k[Len(k)] = s[i])",
        "IF ~(Len(k) > 0 /\\ k[Len(k)] = s[i])",
      ),
  },
  {
    document: page,
    name: "Drill keeps the traces behind it",
    expectedRules: ["DrillFills"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ Settle(<<t>>, TRUE, "drill")',
        '  /\\ Settle(IF Len(shown) > 0 /\\ Top # t /\\ Len(shown) < MaxDepth THEN Append(shown, t) ELSE <<t>>, TRUE, "drill")',
      ),
  },
]
