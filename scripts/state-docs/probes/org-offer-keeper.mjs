const keeper = "desktop-workspace-org-offer-keeper"

export const probes = [
  {
    document: keeper,
    name: "Do not run again after a run changed the offers",
    expectedRules: ["Settled"],
    mutate: (spec) =>
      spec
        .replace(
          "s |-> s]})]\n  /\\ asked' = [asked EXCEPT ![w] = TRUE]",
          "s |-> s]})]\n  /\\ UNCHANGED asked",
        )
        .replace(
          "\\ {o})]\n  /\\ asked' = [asked EXCEPT ![w] = TRUE]",
          "\\ {o})]\n  /\\ UNCHANGED asked",
        ),
  },
  {
    document: keeper,
    name: "Keep every offer for a wanted subject",
    expectedRules: ["Settled"],
    mutate: (spec) =>
      spec.replace("o.s \\notin want \\/ ~Kept(seen, o)", "o.s \\notin want"),
  },
  {
    document: keeper,
    name: "Act on the offers a window read before",
    expectedRules: ["Settled"],
    mutate: (spec) =>
      spec
        .replace(
          "  /\\ seenOffers' = [seenOffers EXCEPT ![w] = offers]\n",
          "  /\\ seenOffers' = seenOffers\n",
        )
        .replace("After(w, offers)", "After(w, seenOffers[w])"),
  },
  {
    document: keeper,
    name: "Post again from the same read",
    expectedRules: ["Bounded"],
    mutate: (spec) =>
      spec
        .replace(
          "       /\\ seenOffers' = [seenOffers EXCEPT ![w] = @ \\cup {[id |-> nextId, s |-> s]}]\n",
          "       /\\ seenOffers' = seenOffers\n",
        )
        .replace(
          "After(w, seenOffers[w] \\cup {[id |-> nextId, s |-> s]})",
          "After(w, seenOffers[w])",
        ),
  },
  {
    document: keeper,
    name: "Want the Mac's shares while it is unlinked",
    expectedRules: ["UnlinkedOffersNothing"],
    mutate: (spec) =>
      spec.replace("Wanted == IF linked THEN shared ELSE {}", "Wanted == shared"),
  },
  {
    document: keeper,
    name: "Take a renewal whichever link is held",
    expectedRules: ["LinkedOnlyByPerson"],
    mutate: (spec) => spec.replace("IF linked /\\ gen = renewing[w]", "IF TRUE"),
  },
]
