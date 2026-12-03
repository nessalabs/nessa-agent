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

const BEFORE = Array.from(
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

export function demoScenario() {
  return { turns: [...demoTurns(), { steps: [...TURNS.mixed, { do: "end" }] }] }
}
