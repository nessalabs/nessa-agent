const reach = "desktop-workspace-teammate-reach"

export const probes = [
  {
    document: reach,
    name: "Take a read asked in an earlier reach",
    expectedRules: ["ChatsFromThisReach"],
    mutate: (spec) => spec.replace("  /\\ r.g = held.gen\n", ""),
  },
  {
    document: reach,
    name: "Take an older read after a newer one",
    expectedRules: ["NewestApplied"],
    mutate: (spec) => spec.replace("  /\\ r.n > held.seq\n", ""),
  },
  {
    document: reach,
    name: "Take a read while the reach is not live",
    expectedRules: ["EndedHoldsNothing"],
    mutate: (spec) => spec.replace('  /\\ reach = "live"\n  /\\ r.g', "  /\\ r.g"),
  },
  {
    document: reach,
    name: "Keep the chats of a reach that ended",
    expectedRules: ["EndedHoldsNothing"],
    mutate: (spec) =>
      spec.replace("[held EXCEPT !.chats = FALSE, !.away = FALSE]", "held"),
  },
  {
    document: reach,
    name: "Keep the chats of a gateway no longer offered",
    expectedRules: ["WithdrawnHoldsNothing"],
    mutate: (spec) =>
      spec.replace(
        "/\\ ~offered /\\ held.present\n     /\\ reach' = None /\\ held' = NoEntry",
        "/\\ ~offered /\\ held.present\n     /\\ reach' = None /\\ held' = [held EXCEPT !.present = FALSE]",
      ),
  },
  {
    document: reach,
    name: "Say nothing when the personal gateway is away",
    expectedRules: ["AwayShown"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ reach' = \"away\"\n  /\\ held' = [held EXCEPT !.away = TRUE]",
        '  /\\ reach\' = "away"\n  /\\ UNCHANGED held',
      ),
  },
  {
    document: reach,
    name: "Still say away once it is live again",
    expectedRules: ["LiveNotAway"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ reach' = \"live\"\n  /\\ held' = [held EXCEPT !.away = FALSE]",
        '  /\\ reach\' = "live"\n  /\\ UNCHANGED held',
      ),
  },
  {
    document: reach,
    name: "Let go while the organization can't be reached",
    expectedRules: ["KeptUntilTold"],
    mutate: (spec) =>
      spec.replace(
        "OrgDown == /\\ orgUp /\\ orgUp' = FALSE /\\ UNCHANGED <<offered, reach, gen, seq, inflight, held, newest, linked, told, route, stale>>",
        "OrgDown == /\\ orgUp /\\ orgUp' = FALSE /\\ held' = NoEntry /\\ reach' = None /\\ newest' = 0 /\\ UNCHANGED <<offered, gen, seq, inflight, linked, told, route, stale>>",
      ),
  },
  {
    document: reach,
    name: "Give a gateway's chats a new route when its reach starts again",
    expectedRules: ["OneRouteWhileHeld"],
    mutate: (spec) =>
      spec.replace(
        "[held EXCEPT !.gen = gen + 1, !.away = held.chats]",
        "[held EXCEPT !.gen = gen + 1, !.route = gen + 1, !.away = held.chats]",
      ),
  },
  {
    document: reach,
    name: "Keep the chats of every gateway once the link ended",
    expectedRules: ["WithdrawnHoldsNothing"],
    mutate: (spec) =>
      spec.replace(
        "/\\ linked /\\ linked' = FALSE\n  /\\ reach' = None /\\ held' = NoEntry",
        "/\\ linked /\\ linked' = FALSE\n  /\\ reach' = None /\\ held' = [held EXCEPT !.present = FALSE]",
      ),
  },
]
