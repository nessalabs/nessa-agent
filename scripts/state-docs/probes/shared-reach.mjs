const reach = "desktop-workspace-shared-reach"

export const probes = [
  {
    document: reach,
    name: "Take a read asked under the account signed in before",
    expectedRules: ["ListedFromThisGeneration"],
    mutate: (spec) => spec.replace("  /\\ r.g = held[r.gw].gen\n", ""),
  },
  {
    document: reach,
    name: "Keep what a gateway listed once it is signed out of or withdrawn",
    expectedRules: ["WithdrawnHoldsNothing"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ held' = [held EXCEPT ![g] = NoEntry]",
        "  /\\ held' = [held EXCEPT ![g] = [NoEntry EXCEPT !.lists = held[g].lists]]",
      ),
  },
  {
    document: reach,
    name: "Start again from nothing when the same account reconnects",
    expectedRules: ["KeptAcrossReconnect"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ live' = [live EXCEPT ![g] = TRUE]\n  /\\ UNCHANGED <<gen, seq, inflight, held, view>>",
        "  /\\ live' = [live EXCEPT ![g] = TRUE]\n  /\\ held' = [held EXCEPT ![g].seq = 0, ![g].lists = FALSE]\n  /\\ UNCHANGED <<gen, seq, inflight, view>>",
      ),
  },
  {
    document: reach,
    name: "End the open work by another gateway's read",
    expectedRules: ["RoutedHome"],
    mutate: (spec) =>
      spec.replace(
        "ViewEnded == view.open /\\ EndedBy(view.gw)",
        "ViewEnded == view.open /\\ \\E g \\in G : EndedBy(g)",
      ),
  },
  {
    document: reach,
    name: "End the open work by a read of a later sign-in",
    expectedRules: ["EndedInItsGeneration"],
    mutate: (spec) =>
      spec.replace(" /\\ held[g].gen = view.g /\\ held[g].seq", " /\\ held[g].seq"),
  },
  {
    document: reach,
    name: "Show the open work again once its reach starts again",
    expectedRules: ["EndedUntilListedAgain"],
    mutate: (spec) =>
      spec.replace(
        'Latched == view.gw = "B" /\\ (ended \\/ ViewEnded \\/ ViewGone)',
        "Latched == FALSE",
      ),
  },
  {
    document: reach,
    name: "Keep the open work ended once it is shared again",
    expectedRules: ["ListedAgainShowsLive"],
    mutate: (spec) =>
      spec.replace(
        "ended' = (view.open /\\ view'.open /\\ Latched /\\ ~ListedAgain(held', LatchedAt))",
        "ended' = (view.open /\\ view'.open /\\ Latched)",
      ),
  },
]
