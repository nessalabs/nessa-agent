const claude = "sdk-mid-turn-input"
const codex = "sdk-mid-turn-input-codex"

const dispatchGuard = `  /\\ turn = "Idle" /\\ steer = 0 /\\ ~owed /\\ st[m] = "Queued"`

const both = (probe) => [
  { ...probe, document: claude, expectedRules: probe.claude },
  { ...probe, document: codex, expectedRules: probe.codex },
]

export const probes = [
  {
    document: claude,
    name: "Send the next prompt while a steer waits for its reply",
    expectedRules: ["NoLeak"],
    mutate: (spec) =>
      spec.replace(dispatchGuard, `  /\\ turn = "Idle" /\\ ~owed /\\ st[m] = "Queued"`),
  },
  {
    document: codex,
    name: "Send the next prompt before the owed restart",
    expectedRules: ["NoFold"],
    mutate: (spec) =>
      spec.replace(
        dispatchGuard,
        `  /\\ turn = "Idle" /\\ steer = 0 /\\ st[m] = "Queued"`,
      ),
  },
  {
    document: claude,
    name: "Only cancel when Stop follows a Claude steer",
    expectedRules: ["CancelledNeverRuns"],
    mutate: (spec) =>
      spec.replace(
        `MayOutliveCancel == steer # 0 \\/ (Vendor = "claude" /\\ steered)`,
        `MayOutliveCancel == steer # 0`,
      ),
  },
  ...both({
    name: "Send a message that may have reached the agent again after the restart",
    claude: ["NoRegive"],
    codex: ["NoRegive"],
    mutate: (spec) =>
      spec
        .replace(
          `  /\\ owed' = FALSE /\\ nAsk' = FALSE /\\ steered' = FALSE\n`,
          `  /\\ owed' = FALSE /\\ nAsk' = FALSE /\\ steered' = FALSE\n  /\\ st' = [m \\in Msgs |-> IF st[m] = "Failed" THEN "Queued" ELSE st[m]]\n`,
        )
        .replace(
          `  /\\ UNCHANGED <<st, join, turn, cur, steer, ran, leaked, folded>>`,
          `  /\\ UNCHANGED <<join, turn, cur, steer, ran, leaked, folded>>`,
        ),
  }),
  {
    document: claude,
    name: "Steer a message typed after Stop into the stopping turn",
    expectedRules: ["NoFold"],
    mutate: (spec) =>
      spec
        .replace(
          `  /\\ IF turn = "Running"\n       THEN st' = [st EXCEPT ![m] = "Held"]`,
          `  /\\ IF turn \\in {"Running", "Stopping"}\n       THEN st' = [st EXCEPT ![m] = "Held"]`,
        )
        .replace(
          `/\\ turn = "Running" /\\ steer = 0 /\\ ~nAsk`,
          `/\\ turn \\in {"Running", "Stopping"} /\\ steer = 0 /\\ ~nAsk`,
        )
        .replace(
          `live == turn = "Running" /\\ cur = join[s]`,
          `live == turn \\in {"Running", "Stopping"} /\\ cur = join[s]`,
        ),
  },
  ...both({
    name: "Count a steer injected after its turn ended as part of it",
    claude: ["NothingStranded"],
    codex: ["NothingStranded"],
    mutate: (spec) =>
      spec.replace(
        `            ELSE CASE r.v = "injected" /\\ live ->`,
        `            ELSE CASE r.v = "injected" ->`,
      ),
  }),
  {
    document: codex,
    name: "Send a startedNewTurn message again without a restart",
    expectedRules: ["NoFold"],
    mutate: (spec) =>
      spec.replace(
        `                        st' = [st EXCEPT ![s] = "Failed"] /\\ join' = [join EXCEPT ![s] = 0] /\\ owed' = TRUE`,
        `                        st' = [st EXCEPT ![s] = "Queued"] /\\ join' = [join EXCEPT ![s] = 0] /\\ UNCHANGED owed`,
      ),
  },
  ...both({
    name: "Keep reading the old pipe after a restart",
    claude: ["NoLeak"],
    codex: ["NoLeak"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ aLater' = {} /\\ aReply' = <<>> /\\ out' = << >>`,
        `  /\\ aLater' = {} /\\ aReply' = <<>> /\\ UNCHANGED out`,
      ),
  }),
  ...both({
    name: "Drop a message still waiting to be steered when the turn ends",
    claude: ["NothingStranded"],
    codex: ["NothingStranded"],
    mutate: (spec) =>
      spec.replace(
        `                  ELSE IF join[m] = t /\\ st[m] = "Held" THEN "Queued"`,
        `                  ELSE IF FALSE THEN "Queued"`,
      ),
  }),
  {
    document: claude,
    name: "Drop a message the agent answered promptRequired for",
    expectedRules: ["NothingStranded"],
    mutate: (spec) =>
      spec.replace(
        `                        st' = [st EXCEPT ![s] = "Queued"] /\\ join' = [join EXCEPT ![s] = 0] /\\ UNCHANGED owed`,
        `                        UNCHANGED <<st, join, owed>>`,
      ),
  },
  {
    document: codex,
    name: "Owe no restart when a steer's reply times out",
    expectedRules: ["NoFold", "NoLeak"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ steer' = 0 /\\ owed' = TRUE`,
        `  /\\ steer' = 0 /\\ UNCHANGED owed`,
      ),
  },
]
