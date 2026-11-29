// Finite safety weakenings for the issues store's own rules: the guarded split
// (docs/state/services/gateway/issue-lifecycle.md) and the change sequence that
// timeline and list paging rest on (docs/state/services/gateway/issue-timeline.md).
// The harness resolves each document through the catalog and never edits its model.
export const probes = [
  {
    document: "gateway-issue-lifecycle",
    name: "Open the sub-issue on the service's check alone, with no check in the insert",
    expectedRules: ["NoLateWrite"],
    mutate: (spec) =>
      spec.replace(
        "SplitAccepts(t) == splitting[2] = version /\\ t = lead /\\ status \\in Open",
        "SplitAccepts(t) == TRUE",
      ),
  },
  {
    document: "gateway-issue-lifecycle",
    name: "Check the lead and the status in the insert but not the version the lead read",
    expectedRules: ["NoLateWrite"],
    mutate: (spec) =>
      spec.replace(
        "SplitAccepts(t) == splitting[2] = version /\\ t = lead /\\ status \\in Open",
        "SplitAccepts(t) == t = lead /\\ status \\in Open",
      ),
  },
  {
    document: "gateway-issue-lifecycle",
    name: "Split from the version the service read itself, not the one the lead's request names",
    expectedRules: ["NoLateWrite"],
    mutate: (spec) =>
      spec.replace("splitting' = <<t, seen[t]>>", "splitting' = <<t, version>>"),
  },
  {
    document: "gateway-issue-timeline",
    name: "Take the change number outside the store's write transaction",
    expectedRules: ["NoneMissed"],
    mutate: (spec) =>
      spec.replace("    /\\ lock = None\n    /\\ lock' = w\n", "    /\\ lock' = w\n"),
  },
  {
    document: "gateway-issue-timeline",
    name: "Read an older page up to and including the cursor",
    expectedRules: ["NoOverlap"],
    mutate: (spec) =>
      spec.replace(
        "Before(c) == {i \\in Items : stamp[i] < c}",
        "Before(c) == {i \\in Items : stamp[i] <= c}",
      ),
  },
  {
    document: "gateway-issue-timeline",
    name: "Set the before cursor from the page the budget did not cut",
    expectedRules: ["NoneMissed"],
    mutate: (spec) =>
      spec.replace(
        "       ELSE LET win == Newest(Before(oldest), k)\n                cut == Min({stamp[i] : i \\in win})",
        "       ELSE LET win == Newest(Before(oldest), k)\n                cut == Min({stamp[i] : i \\in Newest(Before(oldest), Page)})",
      ),
  },
  {
    document: "gateway-issue-timeline",
    name: "Move the after cursor to the newest change instead of the newest returned",
    expectedRules: ["NoneMissed"],
    mutate: (spec) =>
      spec.replace(
        "          /\\ newest' = Max({stamp[i] : i \\in win})\n    /\\ UNCHANGED <<oldest",
        "          /\\ newest' = Max({stamp[i] : i \\in After(newest)})\n    /\\ UNCHANGED <<oldest",
      ),
  },
  {
    document: "gateway-issue-timeline",
    name: "Say there is no older page when the page came back short",
    expectedRules: ["NothingOlderTurnsUp"],
    mutate: (spec) =>
      spec.replace(
        "               /\\ more' = (Before(cut) # {})",
        "               /\\ more' = (Cardinality(win) = Page)",
      ),
  },
  {
    document: "gateway-issue-timeline",
    name: "Stamp both issues of a split with one number",
    expectedRules: ["NoneMissed"],
    mutate: (spec) =>
      spec.replace(
        "Width(S) == Cardinality(S)\nNum(S, base, i) == base + Cardinality({j \\in S : First[j] < First[i]})",
        "Width(S) == 1\nNum(S, base, i) == base",
      ),
  },
  {
    document: "gateway-issue-timeline",
    name: "Keep reading with a cursor from before the store was recreated",
    expectedRules: ["NoneMissed"],
    mutate: (spec) =>
      spec.replace(
        "    /\\ view' = [i \\in Items |-> 0]\n    /\\ started' = FALSE /\\ oldest' = 0 /\\ newest' = 0 /\\ more' = FALSE\n    /\\ UNCHANGED again",
        "    /\\ UNCHANGED <<view, started, oldest, newest, more, again>>",
      ),
  },
  {
    document: "gateway-issue-tree",
    name: "Check a new parent in the service only, not in the store's transaction",
    expectedRules: ["NoLoop"],
    mutate: (spec) =>
      spec.replace(
        'StoreTakes(op) == IF op[1] = "parent" THEN Fits(op[2], op[3]) ELSE MayOpen(op[2])',
        'StoreTakes(op) == IF op[1] = "parent" THEN TRUE ELSE MayOpen(op[2])',
      ),
  },
  {
    document: "gateway-issue-tree",
    name: "Check the new parent's depth but not the levels under the moved issue",
    expectedRules: ["NotTooDeep"],
    mutate: (spec) =>
      spec.replace("Depth(p) + 1 + Height(i) <= MaxDepth)", "Depth(p) + 1 <= MaxDepth)"),
  },
  {
    document: "gateway-issue-tree",
    name: "Read the project's source before the create transaction, not inside it",
    expectedRules: ["TopLevelIsMirror"],
    mutate: (spec) =>
      spec.replace(
        'StoreTakes(op) == IF op[1] = "parent" THEN Fits(op[2], op[3]) ELSE MayOpen(op[2])',
        'StoreTakes(op) == IF op[1] = "parent" THEN Fits(op[2], op[3]) ELSE TRUE',
      ),
  },
]
