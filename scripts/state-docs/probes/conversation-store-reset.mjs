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
    name: "Reset a current store too",
    expectedRules: ["CurrentKept"],
    mutate: (spec) =>
      spec.replace(
        `Reset ==\n  /\\ phase = "Start" /\\ Older /\\ ~Newer`,
        `Reset ==\n  /\\ phase = "Start" /\\ ~Newer`,
      ),
  },
  {
    document: page,
    name: "Reset a store that has a step forward",
    expectedRules: ["SteppedKept"],
    mutate: (spec) =>
      spec.replace(
        `Older == meta = "old" \\/ chan = "old"`,
        `Older == meta \\in {"old", "step"} \\/ chan \\in {"old", "step"}`,
      ),
  },
  {
    document: page,
    name: "Carry the metadata forward but not its session records",
    expectedRules: ["NoOrphanSessions", "SteppedKept"],
    mutate: (spec) =>
      spec.replace(
        `sessions' = IF sessions = "step" THEN "cur" ELSE sessions`,
        `sessions' = sessions`,
      ),
  },
]
