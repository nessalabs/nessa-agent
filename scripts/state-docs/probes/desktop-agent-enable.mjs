const replaceOnce = (spec, from, to) => {
  if (spec.split(from).length !== 2) throw new Error(`not exactly one: ${from}`)
  return spec.replace(from, to)
}

const witness = (spec, claim) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

const document = "desktop-agent-enable"

export const probes = [
  {
    document,
    name: "Keep every description that lands, older snapshots included",
    expectedRules: ["NeverOlder"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "LET keep == Supersedes(StampOf(win.desc), StampOf(r))",
        "LET keep == TRUE",
      ),
  },
  {
    document,
    name: "Order descriptions by snapshot across a gateway restart",
    expectedRules: ["HeldCurrent"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "Supersedes(h, n) == h.epoch # n.epoch \\/ n.snap > h.snap",
        "Supersedes(h, n) == n.snap > h.snap",
      ),
  },
  {
    document,
    name: "Stop saying Enabling as soon as the enable is answered",
    expectedRules: ["DoneMeansSeen"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "IN IF Met(StampOf(win.desc), t, win.pressed)",
        "IN IF TRUE",
      ),
  },
  {
    document,
    name: "Send the gateway's launch instead of the one the window shows",
    expectedRules: ["EnableOnlyShown"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "  /\\ requests' = requests \\cup {win.desc.launch}",
        "  /\\ requests' = requests \\cup {launch}",
      ),
  },
  {
    document,
    name: "Wait on an answer from a gateway process already replaced",
    expectedRules: ["EnablingEnds"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "  \\/ h.epoch # t.epoch /\\ h.epoch # pressed",
        "  \\/ FALSE",
      ),
  },
  {
    document,
    name: "Witness: an enable's answer arrives before its description",
    expectedRules: ["Witness"],
    mutate: (spec) => witness(spec, "win.phase # \"waiting\""),
  },
  {
    document,
    name: "Witness: an enable naming a launch the catalog replaced is refused",
    expectedRules: ["Witness"],
    mutate: (spec) => witness(spec, "~win.problem"),
  },
]
