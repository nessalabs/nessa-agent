export const DEMO = {
  code: "demo code",
  tools: "demo tools",
  diff: "demo diff",
  plan: "demo plan",
  essay: "demo essay",
  mixed: "demo mixed",
  short: "demo short",
}

export const DEMO_KINDS = Object.keys(DEMO)

export const DEMO_SAYS = "On it: "

export const DEMO_EDITS = ["src/compute.ts", "src/cache.ts"]

const FUNCTION_SHAPES = [
  (n) => `export function step${n}(input: Record<string, number>): number {`,
  (n) =>
    `  const total = Object.values(input).reduce((sum, value) => sum + value, 0) // ${n}`,
  (n) => `  if (total > ${n * 7}) return total - ${n}`,
  (n) =>
    `  for (const [key, value] of Object.entries(input)) console.log(key, value * ${n})`,
  () => `  return Math.round(total / Math.max(1, Object.keys(input).length))`,
  () => `}`,
]

export function demoCode(lines) {
  return Array.from({ length: lines }, (_, n) =>
    FUNCTION_SHAPES[n % FUNCTION_SHAPES.length](n),
  ).join("\n")
}

const paragraph = (n) =>
  `Paragraph ${n}. The store keeps one owner for each fact, drops an answer that ` +
  `arrives after a newer one, and holds the reader's place while earlier turns ` +
  `load above them. It runs long enough to wrap across the column at any width.`

const fence = (lang, body) => `\`\`\`${lang}\n${body}\n\`\`\``

export const BEFORE = Array.from(
  { length: 80 },
  (_, n) => `const value${n} = compute(${n})`,
).join("\n")
const AFTER = Array.from({ length: 80 }, (_, n) =>
  n % 5 === 0
    ? `const value${n} = computeCached(${n}, cache)`
    : `const value${n} = compute(${n})`,
).join("\n")

const opening = `${DEMO_SAYS}\${prompt.text}\n\n`

const TURNS = {
  code: [
    {
      do: "text",
      chunks: [
        opening,
        "Here is the change:\n\n",
        fence("ts", demoCode(140)),
        "\n\nAnd its test:\n\n",
        fence("rust", demoCode(40)),
        "\n\nThat covers it.",
      ],
    },
  ],
  tools: [
    { do: "text", chunks: [opening, "Reading the rows first."] },
    { do: "tool", tool: "report_rows", arguments: {}, times: 4 },
    { do: "tool", tool: "link_resources", arguments: {} },
    {
      do: "text",
      chunks: ["\n\nI read the rows and the linked resources. ", paragraph(1)],
    },
  ],
  diff: [
    { do: "text", chunks: [opening, "Editing two files."] },
    { do: "edit", path: DEMO_EDITS[0], oldText: BEFORE, newText: AFTER },
    { do: "edit", path: DEMO_EDITS[1], oldText: null, newText: demoCode(60) },
    {
      do: "text",
      chunks: [`\n\nChanged \`${DEMO_EDITS[0]}\` and added \`${DEMO_EDITS[1]}\`.`],
    },
  ],
  plan: [
    {
      do: "plan",
      steps: ["completed", "completed", "in_progress", "pending", "pending"],
    },
    { do: "text", chunks: [opening, "Plan updated. ", paragraph(2)] },
  ],
  essay: [
    {
      do: "text",
      chunks: [
        opening,
        "## Findings\n\n",
        [3, 4, 5].map(paragraph).join("\n\n"),
        "\n\n### Steps\n\n",
        Array.from(
          { length: 12 },
          (_, n) =>
            `${n + 1}. Run **step ${n + 1}** with \`flag-${n}\` and check the result.`,
        ).join("\n"),
        "\n\n| Name | Count | Note |\n| --- | ---: | --- |\n",
        Array.from({ length: 14 }, (_, n) => `| row-${n} | ${n * 37} | note ${n} |`).join(
          "\n",
        ),
        "\n\n",
        [6, 7].map(paragraph).join("\n\n"),
      ],
    },
  ],
  mixed: [
    { do: "text", chunks: [opening, "Looking first."] },
    { do: "tool", tool: "report_rows", arguments: {} },
    { do: "text", chunks: ["\n\n", fence("ts", demoCode(30)), "\n\n", paragraph(8)] },
    { do: "edit", path: "src/mixed.ts", oldText: "a\nb\nc\n", newText: "a\nB\nc\nd\n" },
    { do: "text", chunks: ["\n\nDone."] },
  ],
  short: [{ do: "text", chunks: [opening, "Done."] }],
}

export function demoTurns() {
  return DEMO_KINDS.map((kind) => ({
    when: DEMO[kind],
    steps: [...TURNS[kind], { do: "end" }],
  }))
}

export const TOUR = {
  changes: "Tour: change two files on this branch",
  plan: "Tour: keep a plan while you work",
  question: "Tour: ask me before you publish",
  permission: "Tour: ask before reading the rows",
  publish: "Tour: publish the weekly report",
  retry: "Tour: recover from an overloaded model",
  fail: "Tour: a turn that fails",
  limit: "Tour: run into the usage limit",
  table: "Tour: a table and a command to run",
}

export const TOUR_REPORT = "reports/weekly.md"

const TOUR_QUESTION = {
  message: "Two things before I publish the notes",
  fields: [
    {
      key: "where",
      prompt: "Where should the notes go?",
      options: [
        { value: "staging", label: "Staging" },
        { value: "production", label: "Production" },
      ],
    },
    {
      key: "when",
      prompt: "When should they go out?",
      options: [
        { value: "today", label: "Today" },
        { value: "tomorrow", label: "Tomorrow" },
      ],
    },
  ],
}

const TOUR_TABLE = [
  "| Service | Requests | p95 (ms) | Errors |",
  "| --- | ---: | ---: | ---: |",
  "| gateway | 48,210 | 41 | 3 |",
  "| conversations | 31,877 | 66 | 0 |",
  "| issues | 9,402 | 58 | 1 |",
  "| outputs | 2,115 | 112 | 0 |",
].join("\n")

const TOUR_TURNS = {
  changes: TURNS.diff,
  plan: [
    {
      do: "tool",
      server: "nessa-agents",
      tool: "update_plan",
      save: "planned",
      arguments: {
        steps: [
          { text: "Read the failing test", status: "done" },
          { text: "Find where the row is built", status: "done" },
          { text: "Write the fix", status: "in_progress" },
          { text: "Run the suite", status: "pending" },
        ],
      },
    },
    { do: "text", chunks: [opening, "The plan is in the tray above the composer."] },
  ],
  question: [
    { do: "text", chunks: [opening, "I need two answers first."] },
    { do: "question", ...TOUR_QUESTION, save: "asked" },
    {
      do: "text",
      chunks: ["\n\nGoing with ${asked.content.where}, ${asked.content.when}."],
    },
  ],
  permission: [
    { do: "text", chunks: [opening, "I need to read the rows."] },
    {
      do: "permission",
      tool: "report_rows",
      arguments: {},
      title: "Read the report rows",
      on: {
        "allow-once": [
          { do: "tool", tool: "report_rows", arguments: {} },
          { do: "text", chunks: ["\n\nRead them."] },
        ],
        "deny-once": [{ do: "text", chunks: ["\n\nLeft them alone."] }],
      },
    },
  ],
  publish: [
    {
      do: "write",
      path: TOUR_REPORT,
      text: `# Weekly report\n\n${TOUR_TABLE}\n\n${paragraph(9)}\n`,
    },
    {
      do: "tool",
      server: "nessa-agents",
      tool: "publish_file",
      save: "published",
      arguments: { path: TOUR_REPORT },
    },
    { do: "text", chunks: [opening, `Published \`${TOUR_REPORT}\` to Outputs.`] },
  ],
  fail: [
    { do: "fail", message: "The agent's connection closed before the turn finished." },
  ],
  table: [
    {
      do: "text",
      chunks: [
        opening,
        "Here are this week's numbers:\n\n",
        TOUR_TABLE,
        "\n\nRun this to check them yourself:\n\n",
        fence("sh", "nessa stats --week --service gateway"),
      ],
    },
  ],
}

export function tourTurns() {
  return [
    {
      when: "The request was:\n\n" + TOUR.retry,
      steps: [{ do: "text", chunks: ["Recovered on the second try."] }, { do: "end" }],
    },
    {
      when: TOUR.retry,
      steps: [{ do: "fail", message: "Provider overloaded (529). Try again shortly." }],
    },
    { when: TOUR.limit, steps: [{ do: "usage-limit" }] },
    ...Object.entries(TOUR_TURNS).map(([kind, steps]) => ({
      when: TOUR[kind],
      steps: kind === "fail" ? steps : [...steps, { do: "end" }],
    })),
  ]
}

export function demoScenario() {
  return {
    turns: [...tourTurns(), ...demoTurns(), { steps: [...TURNS.mixed, { do: "end" }] }],
  }
}
