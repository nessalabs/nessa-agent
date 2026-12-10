const replaceOnce = (spec, from, to) => {
  if (spec.split(from).length !== 2) throw new Error(`not exactly one: ${from}`)
  return spec.replace(from, to)
}

const witness = (spec, claim) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

const document = "desktop-agent-runtimes"

export const probes = [
  {
    document,
    name: "Apply a read answered on a connection that has since dropped",
    expectedRules: ["HeldCurrent"],
    mutate: (spec) =>
      replaceOnce(spec, "/\\ frames' = <<>> /\\ read' = None /\\", "/\\ frames' = <<>> /\\ UNCHANGED read /\\"),
  },
  {
    document,
    name: "Take every frame and read, older generations included",
    expectedRules: ["NeverOlder"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "Newer(h, f) == IF h.epoch # f.epoch THEN f ELSE IF f.gen > h.gen THEN f ELSE h",
        "Newer(h, f) == f",
      ),
  },
  {
    document,
    name: "Order frames by generation across a gateway restart",
    expectedRules: ["HeldCurrent"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "Newer(h, f) == IF h.epoch # f.epoch THEN f ELSE IF f.gen > h.gen THEN f ELSE h",
        "Newer(h, f) == IF f.gen > h.gen THEN f ELSE h",
      ),
  },
  {
    document,
    name: "Stop checking at the next frame, whatever its generation",
    expectedRules: ["DoneMeansSeen"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "Settled(t, h) == t # None /\\ (t.epoch # h.epoch \\/ h.gen >= t.gen)",
        "Settled(t, h) == t # None",
      ),
  },
  {
    document,
    name: "Stop checking as soon as the Re-check is answered",
    expectedRules: ["DoneMeansSeen"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "    THEN IF h.gen >= a.gen THEN None ELSE [epoch |-> a.epoch, gen |-> a.gen]",
        "    THEN None",
      ),
  },
  {
    document,
    name: "Wait on an answer from a gateway process already replaced",
    expectedRules: ["CheckingEnds"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "    ELSE IF h.epoch = e THEN [epoch |-> a.epoch, gen |-> a.gen] ELSE None",
        "    ELSE [epoch |-> a.epoch, gen |-> a.gen]",
      ),
  },
  {
    document,
    name: "Witness: a Re-check answer arrives before its status",
    expectedRules: ["Witness"],
    mutate: (spec) => witness(spec, "~(target # None /\\ ~asking)"),
  },
  {
    document,
    name: "Witness: a Re-check is answered by the process that replaced the one asked",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(spec, "~(target # None /\\ target.epoch # held.epoch)"),
  },
  {
    document,
    name: "Witness: a Re-check ends with the status it started",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(
        spec,
        "~(~Checking /\\ waited # None /\\ held = waited)",
      ),
  },
]
