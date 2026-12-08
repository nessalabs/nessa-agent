function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique sim-clock text was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const edits = (spec, pairs) =>
  pairs.reduce((text, [before, after]) => replaceExactlyOnce(text, before, after), spec)

export const probes = [
  {
    document: "tooling-sim-clock",
    name: "A sleeper subscribes to warps after reading the offset",
    expectedRules: ["DueSleeperNeverStuck"],
    mutate: (spec) =>
      edits(spec, [
        [
          "/\\ sub' = [sub EXCEPT ![s] = TRUE]\n  /\\ used'",
          "/\\ sub' = sub\n  /\\ used'",
        ],
        [
          '/\\ st\' = [st EXCEPT ![s] = "armed"]\n  /\\ UNCHANGED <<real, offset, seen, pend, sub, stale, req, dl, used, rounds>>',
          "/\\ st' = [st EXCEPT ![s] = \"armed\"]\n  /\\ sub' = [sub EXCEPT ![s] = TRUE]\n  /\\ UNCHANGED <<real, offset, seen, pend, stale, req, dl, used, rounds>>",
        ],
      ]),
  },
  {
    document: "tooling-sim-clock",
    name: "A warp notice does not re-arm the timer",
    expectedRules: ["DueSleeperNeverStuck"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "/\\ used' = [used EXCEPT ![s] = seen[OwnerOf[s]]]",
        "/\\ used' = used",
      ),
  },
  {
    document: "tooling-sim-clock",
    name: "The timer fires one tick early",
    expectedRules: ["WakeNeverEarly"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "/\\ real >= dl[s] - used[s]",
        "/\\ real >= dl[s] - used[s] - 1",
      ),
  },
  {
    document: "tooling-sim-clock",
    name: "Jitter can shorten a sleep",
    expectedRules: ["WakeNeverEarly"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "/\\ dl' = [dl EXCEPT ![s] = View(p) + d + j]",
        "/\\ dl' = [dl EXCEPT ![s] = View(p) + d - j]",
      ),
  },
  {
    document: "tooling-sim-clock",
    name: "An interval bursts missed ticks after a warp",
    expectedRules: ["NoBurst"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "NextTick(s) == View(OwnerOf[s]) - ((View(OwnerOf[s]) - req[s]) % Period) + Period",
        "NextTick(s) == req[s] + Period",
      ),
  },
  {
    document: "tooling-sim-clock",
    name: "A late warp notice moves a process's view back",
    expectedRules: ["ViewNeverBack"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "/\\ seen' = [seen EXCEPT ![p] = Max(seen[p], v)]",
        "/\\ seen' = [seen EXCEPT ![p] = v]",
      ),
  },
  {
    document: "tooling-sim-clock",
    name: "An interval re-sleeps on the offset it had before",
    expectedRules: ["DueSleeperNeverStuck"],
    mutate: (spec) =>
      replaceExactlyOnce(
        spec,
        "            /\\ used' = [used EXCEPT ![s] = seen[p]]\n            /\\ stale' = [stale EXCEPT ![s] = FALSE]",
        "            /\\ used' = used\n            /\\ stale' = [stale EXCEPT ![s] = FALSE]",
      ),
  },
]
