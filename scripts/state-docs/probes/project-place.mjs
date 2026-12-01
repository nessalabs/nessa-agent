const place = "desktop-workspace-project-place"
const starts = "desktop-workspace-project-place-starts"

export const probes = [
  {
    document: place,
    name: "Send a pick back to the Mac while the surface's commit is still out",
    expectedRules: ["OneCommit"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ IF pick[s].phase = "committing"',
        '  /\\ IF pick[s].phase = "committing" /\\ t = "box"',
      ),
  },
  {
    document: place,
    name: "Make a box on every ensure instead of finding the person's",
    expectedRules: ["OneBox"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ boxes' = IF boxes = 0 THEN 1 ELSE boxes",
        "  /\\ boxes' = boxes + 1",
      ),
  },
  {
    document: place,
    name: "Make the twin without its request id",
    expectedRules: ["OneTwin"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ twins' = IF twins = 0 THEN 1 ELSE twins",
        "  /\\ twins' = twins + 1",
      ),
  },
  {
    document: place,
    name: "Commit before the twin exists, with no twin check at the gateway",
    expectedRules: ["HomeExists", "SessionsInChannels"],
    mutate: (spec) =>
      spec
        .replace(
          '     THEN /\\ jobs\' = (jobs \\ {j}) \\cup {Job(j.s, "twin", j.v, j.t)} /\\ UNCHANGED pick',
          '     THEN /\\ pick\' = [pick EXCEPT ![j.s].phase = "committing"]\n          /\\ jobs\' = (jobs \\ {j}) \\cup {Job(j.s, "commit", j.v, j.t)}',
        )
        .replace(' /\\ (j.t = "mac" \\/ twins > 0)', ""),
  },
  {
    document: place,
    name: "Take the pick's place as the home instead of reading the root again",
    expectedRules: ["SessionsInChannels"],
    mutate: (spec) =>
      spec.replace(
        "  /\\ view' = [view EXCEPT ![s] = [home |-> home, ver |-> ver]]",
        "  /\\ view' = [view EXCEPT ![s] = [home |-> pick[s].target, ver |-> ver]]",
      ),
  },
  {
    document: place,
    name: "Delete the box while a project's home is on it",
    expectedRules: ["HomeExists", "HomeHasFiles"],
    mutate: (spec) =>
      spec.replace('  /\\ boxes > 0 /\\ home # "box" /\\', "  /\\ boxes > 0 /\\"),
  },
  {
    document: place,
    name: "Settle a pick whose commit was refused",
    expectedRules: ["LastPickWins"],
    mutate: (spec) =>
      spec.replace(
        'IF j.v = p.v /\\ j.ans = "ok" THEN "settled"',
        'IF j.v = p.v THEN "settled"',
      ),
  },
  {
    document: place,
    name: "Answer the twin step before the folder is copied into it",
    expectedRules: ["HomeHasFiles"],
    mutate: (spec) => spec.replace("  /\\ seeded' = TRUE\n", "  /\\ UNCHANGED seeded\n"),
  },
  {
    document: starts,
    name: "Keep a draft on the gateway it was opened on",
    expectedRules: ["DraftAtHome", "StartsAtHome"],
    mutate: (spec) =>
      spec.replace(
        '  /\\ draft\' = IF draft = "none" THEN "none" ELSE home\n  /\\ UNCHANGED <<home, moves, started, coords>>',
        "  /\\ UNCHANGED <<home, moves, started, coords, draft>>",
      ),
  },
  {
    document: starts,
    name: "Show the coordinator chat at the home even where it began elsewhere",
    expectedRules: ["ShownBegun"],
    mutate: (spec) =>
      spec.replace(
        'Shown ==\n  IF "mac" \\in view.coords THEN "mac"\n  ELSE IF "box" \\in view.coords THEN "box"\n  ELSE view.home',
        "Shown == view.home",
      ),
  },
]
