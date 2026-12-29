const page = "storage-conversation-reset"

export const probes = [
  {
    document: page,
    name: "Open an older store as it is",
    expectedRules: ["NeverOpensOld"],
    mutate: (spec) =>
      spec.replace(
        `Open ==\n  /\\ phase = "Start" /\\ ~Older /\\ ~Newer /\\ meta = "cur" /\\ chan = "cur"`,
        `Open ==\n  /\\ phase = "Start" /\\ ~Newer /\\ meta # "none" /\\ chan # "none"`,
      ),
  },
  {
    document: page,
    name: "Reset the stores but keep the session records",
    expectedRules: ["NoOrphanSessions"],
    mutate: (spec) =>
      spec.replace(
        `/\\ meta' = "none" /\\ chan' = "none" /\\ sessions' = "none"\n  /\\ aside' = TRUE\n  /\\ UNCHANGED <<phase, meta0, chan0>>`,
        `/\\ meta' = "none" /\\ chan' = "none"\n  /\\ aside' = TRUE\n  /\\ UNCHANGED <<sessions, phase, meta0, chan0>>`,
      ),
  },
  {
    document: page,
    name: "Reset even when a store is newer",
    expectedRules: ["NewerPreserved"],
    mutate: (spec) =>
      spec.replace(
        `Reset ==\n  /\\ phase = "Start" /\\ Older /\\ ~Newer`,
        `Reset ==\n  /\\ phase = "Start" /\\ Older`,
      ),
  },
  {
    document: page,
    name: "Reset a store an upgrade step reaches",
    expectedRules: ["NearKept"],
    mutate: (spec) =>
      spec.replace(
        `Older == meta = "old" \\/ chan = "old"`,
        `Older == meta = "old" \\/ chan \\in {"old", "near"}`,
      ),
  },
  {
    document: page,
    name: "Reset metadata an upgrade step reaches",
    expectedRules: ["NearKept"],
    mutate: (spec) =>
      spec.replace(
        `Older == meta = "old" \\/ chan = "old"`,
        `Older == meta \\in {"old", "near"} \\/ chan = "old"`,
      ),
  },
  {
    document: page,
    name: "Reset a current store too",
    expectedRules: ["CurrentKept"],
    mutate: (spec) =>
      spec.replace(
        `Reset ==\n  /\\ phase = "Start" /\\ Older /\\ ~Newer`,
        `Reset ==\n  /\\ phase = "Start" /\\ ~Newer`,
      ),
  },
]
