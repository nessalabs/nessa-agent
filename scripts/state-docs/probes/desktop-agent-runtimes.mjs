const replaceOnce = (spec, from, to) => {
  if (spec.split(from).length !== 2) throw new Error(`not exactly one: ${from}`)
  return spec.replace(from, to)
}

const witness = (spec, claim) =>
  replaceOnce(spec, "\nWitness == TRUE", `\nWitness == ${claim}`)

const newer =
  "Newer(h, f) == IF h.epoch # f.epoch THEN f ELSE IF f.gen > h.gen THEN f ELSE h"

const document = "desktop-agent-runtimes"

export const probes = [
  {
    document,
    name: "Take every frame and read, older generations included",
    expectedRules: ["NeverOlder"],
    mutate: (spec) => replaceOnce(spec, newer, "Newer(h, f) == f"),
  },
  {
    document,
    name: "Order frames by generation across a gateway restart",
    expectedRules: ["HeldCurrent"],
    mutate: (spec) =>
      replaceOnce(spec, newer, "Newer(h, f) == IF f.gen > h.gen THEN f ELSE h"),
  },
  {
    document,
    name: "Apply a read answered on a connection that has since dropped",
    expectedRules: ["HeldCurrent"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "/\\ frames' = <<>> /\\ read' = None /\\ requests' = 0",
        "/\\ frames' = <<>> /\\ UNCHANGED read /\\ requests' = 0",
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
    mutate: (spec) => witness(spec, "~(win.target # None /\\ ~win.asking)"),
  },
  {
    document,
    name: "Witness: a Re-check is answered by the process that replaced the one asked",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(spec, "~(win.target # None /\\ win.target.epoch # win.held.epoch)"),
  },
  {
    document,
    name: "Witness: a Re-check ends with the status it started",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      witness(spec, "~(~Checking /\\ win.waited # None /\\ win.held = win.waited)"),
  },
]
