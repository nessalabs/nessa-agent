const replaceOnce = (spec, from, to) => {
  if (spec.split(from).length !== 2) throw new Error(`not exactly one: ${from}`)
  return spec.replace(from, to)
}

const witness = (spec, claim) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

const document = "desktop-failure-toasts"

export const probes = [
  {
    document,
    name: "Give a repeated failure a card of its own",
    expectedRules: ["OneToastPerKey"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "  /\\ LET same == {i \\in Indices : toasts[i].key = k}",
        "  /\\ LET same == {}",
      ),
  },
  {
    document,
    name: "Keep every card instead of the newest few",
    expectedRules: ["OneToastPerKey"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "Newest(s) == IF Cardinality(Passing(s)) > Kept THEN Without(s, Oldest(Passing(s))) ELSE s",
        "Newest(s) == s",
      ),
  },
  {
    document,
    name: "Fold a repeat into its card where it stands",
    expectedRules: ["LastRaisedInFront"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "                 ELSE Append(Without(toasts, CHOOSE i \\in same : TRUE), fresh)",
        "                 ELSE [toasts EXCEPT ![CHOOSE i \\in same : TRUE] = fresh]",
      ),
  },
  {
    document,
    name: "Run the countdowns again when any one hold ends",
    expectedRules: ["HeldStandsStill"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "  /\\ LET next == IF holds' = {} THEN",
        "  /\\ LET next == IF TRUE THEN",
      ),
  },
  {
    document,
    name: "Close a held card whose timer comes due",
    expectedRules: ["NeverEarly"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "Expires(t, f) == t.key \\notin ToSee /\\ t.version = f.version /\\ t.running /\\ t.left = 0",
        "Expires(t, f) == t.key \\notin ToSee /\\ t.version = f.version /\\ t.left = 0",
      ),
  },
  {
    document,
    name: "Trust a timer asked for before a hold, after the hold ends",
    expectedRules: ["NeverEarly"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "Expires(t, f) == t.key \\notin ToSee /\\ t.version = f.version /\\ t.running /\\ t.left = 0",
        "Expires(t, f) == t.key \\notin ToSee /\\ t.version = f.version /\\ t.running",
      ),
  },
  {
    document,
    name: "Leave the timer alone when the last hold ends",
    expectedRules: ["SoonestHasTimer"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "                 ELSE toasts\n     IN /\\ toasts' = next\n        /\\ timers' = Schedule(timers, next)",
        "                 ELSE toasts\n     IN /\\ toasts' = next\n        /\\ timers' = timers",
      ),
  },
  {
    document,
    name: "Push out the oldest card although it has to be seen",
    expectedRules: ["StaysUntilClosed"],
    mutate: (spec) =>
      replaceOnce(spec, "Without(s, Oldest(Passing(s))) ELSE s", "Without(s, 1) ELSE s"),
  },
  {
    document,
    name: "Witness: a timer for an older version fires and leaves the folded card",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        "~(\\E i \\in Indices : toasts[i].version > 1 /\\ \\E f \\in timers : f.key = toasts[i].key /\\ f.version < toasts[i].version /\\ f.in = 0)",
      ),
  },
  {
    document,
    name: "Witness: a card is held while the timer asked for before the hold comes due",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        "~(holds # {} /\\ \\E i \\in Indices : \\E f \\in timers : f.key = toasts[i].key /\\ f.version = toasts[i].version /\\ f.in = 0)",
      ),
  },
]
