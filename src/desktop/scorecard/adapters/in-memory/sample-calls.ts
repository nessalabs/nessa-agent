import type { ToolGroupKind, ToolRun, ToolRunEnd } from "../../model/scorecard"

export interface SampleCall {
  readonly kind: ToolGroupKind
  readonly target: string
  readonly run: ToolRun
}

type Step = readonly [ToolGroupKind, string, ToolRunEnd]

const took = (seconds: number): ToolRunEnd => ({ state: "completed", ms: seconds * 1000 })
const failed: ToolRunEnd = { state: "failed", why: "exit_code" }

const callsOf = (
  turns: readonly { readonly text: string; readonly steps: readonly Step[] }[],
): readonly SampleCall[] =>
  turns.flatMap(({ text, steps }, turn) =>
    steps.map(([kind, target, end], at) => ({
      kind,
      target,
      run: {
        id: `call-${turn + 1}-${at + 1}`,
        turn: turn + 1,
        turnText: text,
        spot: { turnId: `turn-${turn + 1}`, toolCallId: `call-${turn + 1}-${at + 1}` },
        end,
      },
    })),
  )

const firstTurns = [
  {
    text: "Let the workspace hold two or three conversations side by side.",
    steps: [
      ["read", "workspace-layout.tsx", took(4)],
      ["read", "split-view-math.ts", took(8)],
      ["search", "SplitView", { state: "failed", why: null }],
    ],
  },
  {
    text: "Good. Cap it at four, past that nothing is readable at 1440.",
    steps: [["edit", "workspace-panes.tsx", took(3)]],
  },
] as const

const lastTurn = {
  text: "Light up the focused pane, run the tests, then push.",
  steps: [
    ["edit", "workspace-panes.css", took(2)],
    ["edit", "workspace-panes.css", took(2)],
    ["command", "pnpm test pane-layout", failed],
    ["edit", "pane-layout.ts", took(2)],
    ["command", "pnpm test pane-layout", took(6)],
    ["command", "git push", { state: "not_run", by: "you" }],
  ],
} as const

export const sampleCalls = callsOf([...firstTurns, lastTurn])

const parts = [
  "pane-layout",
  "workspace-panes",
  "split-view",
  "drop-target",
  "composer",
  "transcript",
  "sidebar",
  "titlebar",
  "tab-strip",
  "focus-ring",
  "resize-handle",
  "layout-store",
]
const said = [
  "Keep the drop outline inside the pane.",
  "The handle should be easier to grab.",
  "Focus is lost when a pane closes.",
  "Make it work with the sidebar closed.",
  "Remember the layout after a restart.",
]

const pick = (from: readonly string[], at: number): string => from[at % from.length] ?? ""

const longStep = (n: number): Step => {
  const part = pick(parts, (n * 7) % 31)
  if (n % 10 < 5) return ["read", `${part}${n % 3 ? ".tsx" : ".css"}`, took(1 + (n % 5))]
  if (n % 10 === 5) return ["search", part, took(1)]
  if (n % 10 < 8) return ["edit", `${part}.tsx`, took(1 + (n % 3))]
  if (n % 20 === 8) return ["command", "pnpm lint", n % 60 === 8 ? took(9) : failed]
  return [
    "command",
    `pnpm test ${part}`,
    n % 70 === 9 && n < 900 ? failed : took(4 + (n % 30)),
  ]
}

export const longCalls = callsOf([
  ...firstTurns,
  ...Array.from({ length: 84 }, (_, turn) => ({
    text: pick(said, turn),
    steps: Array.from({ length: 15 }, (_, at) => longStep(turn * 15 + at)),
  })),
  lastTurn,
])
