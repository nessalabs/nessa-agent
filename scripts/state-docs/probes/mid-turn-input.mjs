const claude = "sdk-mid-turn-input"
const codex = "sdk-mid-turn-input-codex"

export const probes = [
  {
    document: claude,
    name: "Send the next prompt while a steer waits for its reply",
    expectedRules: ["NoLeak"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ turn = "Idle" /\\ steer = 0 /\\ st[m] = "Queued"`,
        `  /\\ turn = "Idle" /\\ st[m] = "Queued"`,
      ),
  },
  {
    document: codex,
    name: "Send the next prompt while a steer waits for its reply",
    expectedRules: ["NoFold"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ turn = "Idle" /\\ steer = 0 /\\ st[m] = "Queued"`,
        `  /\\ turn = "Idle" /\\ st[m] = "Queued"`,
      ),
  },
  {
    document: claude,
    name: "Steer while the agent's question is open",
    expectedRules: ["NoFold"],
    mutate: (spec) => spec.replace(`/\\ steer = 0 /\\ ~nAsk`, `/\\ steer = 0`),
  },
  {
    document: claude,
    name: "Ignore a question read before the steer's reply",
    expectedRules: ["NoFold"],
    mutate: (spec) =>
      spec.replace(`/\\ doubt' = (doubt \\/ steerDoubt)`, `/\\ doubt' = doubt`),
  },
  {
    document: codex,
    name: "Adopt nothing and restart nothing after startedNewTurn",
    expectedRules: ["NoFold"],
    mutate: (spec) =>
      spec.replace(
        `            /\\ turn' = (IF turn = "Idle" THEN "Resetting" ELSE turn)\n            /\\ doubt' = TRUE /\\ UNCHANGED cur`,
        `            /\\ UNCHANGED <<turn, doubt, cur>>`,
      ),
  },
  {
    document: claude,
    name: "Keep reading the old pipe after a restart",
    expectedRules: ["NoLeak"],
    mutate: (spec) => spec.replace(`  /\\ out' = << >>\n`, `  /\\ UNCHANGED out\n`),
  },
  {
    document: codex,
    name: "Keep reading the old pipe after a restart",
    expectedRules: ["NoLeak"],
    mutate: (spec) => spec.replace(`  /\\ out' = << >>\n`, `  /\\ UNCHANGED out\n`),
  },
  {
    document: claude,
    name: "Drop a message still waiting to be steered when the turn ends",
    expectedRules: ["NothingStranded"],
    mutate: (spec) =>
      spec.replace(
        `                  ELSE IF join[m] = t /\\ st[m] = "Held" THEN "Queued"`,
        `                  ELSE IF FALSE THEN "Queued"`,
      ),
  },
  {
    document: codex,
    name: "Drop a message still waiting to be steered when the turn ends",
    expectedRules: ["NothingStranded"],
    mutate: (spec) =>
      spec.replace(
        `                  ELSE IF join[m] = t /\\ st[m] = "Held" THEN "Queued"`,
        `                  ELSE IF FALSE THEN "Queued"`,
      ),
  },
  {
    document: claude,
    name: "Drop a message the agent answered promptRequired for",
    expectedRules: ["NothingStranded"],
    mutate: (spec) =>
      spec.replace(
        `               ELSE (st' = [st EXCEPT ![s] = "Queued"] /\\ join' = [join EXCEPT ![s] = 0])\n            /\\ UNCHANGED <<turn, cur, doubt>>`,
        `               ELSE UNCHANGED <<st, join>>\n            /\\ UNCHANGED <<turn, cur, doubt>>`,
      ),
  },
]
