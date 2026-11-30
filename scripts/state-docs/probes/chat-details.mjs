const card = "desktop-workspace-chat-details-card"

export const probes = [
  {
    document: card,
    name: "Pause the keys without emptying own",
    expectedRules: ["NoShortcutInView", "CardClosedInView"],
    mutate: (spec) =>
      spec.replace(
        'Own == IF views = {} THEN {"toggleChatDetails"} ELSE {}',
        'Own == {"toggleChatDetails"}',
      ),
  },
  {
    document: card,
    name: "Leave the card open when a view opens",
    expectedRules: ["CardClosedInView"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ card' = [q \\in Panes |-> \"closed\"]\n  /\\ ResetView\n  /\\ UNCHANGED <<alive, focus, ranInView>>",
        "  /\\ ResetView\n  /\\ UNCHANGED <<alive, focus, card, ranInView>>",
      ),
  },
  {
    document: card,
    name: "Open a view from the side chat beside the open one",
    expectedRules: ["OneView"],
    mutate: (spec) =>
      spec.replace(
        '/\\ views\' = {[kind |-> "decisions", session |-> v.session]}',
        '/\\ views\' = views \\cup {[kind |-> "decisions", session |-> v.session]}',
      ),
  },
  {
    document: card,
    name: "Keep the view when its session leaves",
    expectedRules: ["ViewHasSession"],
    mutate: (spec) =>
      spec.replace(
        "/\\ views' = {v \\in views : v.session # p}",
        "/\\ views' = views",
      ),
  },
  {
    document: card,
    name: "Open a card without closing the other",
    expectedRules: ["OneCard"],
    mutate: (spec) =>
      spec.replace(
        "ELSE [CloseOthers(p) EXCEPT ![p] = \"opening\"]",
        "ELSE [card EXCEPT ![p] = \"opening\"]",
      ),
  },
  {
    document: card,
    name: "Open Diff with the sidebar as it was",
    expectedRules: ["FirstDiffHidden"],
    mutate: (spec) =>
      spec.replace(
        'THEN IF chosen = "unset" THEN TRUE ELSE chosen = "hidden"',
        'THEN IF chosen = "unset" THEN hidden ELSE chosen = "hidden"',
      ),
  },
  {
    document: card,
    name: "Hide the sidebar on every switch to Diff",
    expectedRules: ["ChoiceKept"],
    mutate: (spec) =>
      spec.replace(
        'THEN IF chosen = "unset" THEN TRUE ELSE chosen = "hidden"',
        "THEN TRUE",
      ),
  },
]
