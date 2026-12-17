import { flow, type Feature, type PlayContext, type State } from "@nessalabs/lightbox"
import type { ReactNode } from "react"
import { CodeBlockProvider } from "@nessa-ui/react/code-block"
import { readDashboard, type Dashboard } from "../../../model/dashboard/dashboard"
import type { TraceTarget } from "../../../model/dashboard/trace"
import { DashboardArtifact, DashboardView } from "./dashboard-artifact"
import { desktop, openChat } from "../../../../lightbox/window"
import { sampleIssuesDashboard } from "../../../testing"
import "../artifacts.css"

export default {
  title: "Artifacts/Dashboard",
  about:
    "A dashboard artifact: every tile, chart and table worked out from one source file, and the panel that shows where any number comes from.",
  widths: [1100, 640],
} satisfies Feature

function sampleDashboard(): Dashboard {
  const read = readDashboard(sampleIssuesDashboard)
  if (read.kind !== "read") throw new Error(read.problem)
  return read.dashboard
}

const variations: Dashboard = (() => {
  const base = sampleDashboard()
  return {
    ...base,
    title: "Every variation",
    summary:
      "Inline numbers in a sentence: {total} issues, {closedShare} closed, a median of {daysToClose}, and one that cannot be worked out: {loop}.",
    metrics: [
      ...base.metrics,
      {
        id: "loop",
        label: "Worked out from itself",
        description: "A ratio whose inputs lead back to it, so it has no value.",
        source: "issues",
        format: "number",
        formula: { ratio: { of: "loop", to: "total" } },
      },
    ],
    blocks: [
      {
        kind: "stats",
        items: [
          { metric: "total" },
          { metric: "closed", of: "total" },
          { metric: "closedShare", meter: true },
          { metric: "total", trend: "perWeek" },
        ],
      },
      {
        kind: "stats",
        items: [
          { metric: "daysToClose" },
          { metric: "bugsClosed", of: "bugs" },
          { metric: "loop" },
        ],
      },
      {
        kind: "split",
        items: [
          {
            kind: "donut",
            title: "Closed and open",
            metrics: ["closed", "open"],
            center: "closedShare",
          },
          { kind: "trend", metric: "perWeek" },
        ],
      },
      { kind: "bars", metric: "byLabel" },
      { kind: "table", metric: "openList" },
    ],
  }
})()

function Frame({ children }: { children: ReactNode }) {
  const dark = document.documentElement.classList.contains("dark")
  return (
    <CodeBlockProvider mode={dark ? "dark" : "light"}>
      <div className="artifact-pane-body" style={{ height: 760 }}>
        {children}
      </div>
    </CodeBlockProvider>
  )
}

async function shown(canvas: HTMLElement, selector: string): Promise<HTMLElement> {
  for (let tries = 0; tries < 150; tries++) {
    const found = canvas.querySelector<HTMLElement>(selector)
    if (found) return found
    await new Promise((resolve) => setTimeout(resolve, 20))
  }
  throw new Error(`${selector} never appeared`)
}

function view(
  dashboard: Dashboard,
  shownTargets: readonly TraceTarget[],
  play: (context: PlayContext) => Promise<void>,
): State {
  return {
    render: () => (
      <Frame>
        <DashboardView dashboard={dashboard} version="v1" initial={shownTargets} />
      </Frame>
    ),
    play,
  }
}

const resultIs =
  (expected: string) =>
  async ({ canvas, check }: PlayContext) => {
    const result = await shown(canvas, "[data-trace-result]")
    check(`The panel shows ${expected}`, result.textContent === expected)
  }

export const EveryVariation = view(variations, [], async ({ canvas, check }) => {
  await shown(canvas, "[data-dashboard]")
  check("Every block draws", canvas.querySelectorAll(".dashboard-card").length === 4)
  check(
    "A number that cannot be worked out shows a dash, not a guess",
    canvas.querySelector("[data-traced='loop']") === null,
  )
})

export const TracingACount = view(
  sampleDashboard(),
  [{ metric: "closed" }],
  resultIs("47"),
)

export const TracingARatio = view(
  sampleDashboard(),
  [{ metric: "closedShare" }],
  async (context) => {
    await resultIs("78%")(context)
    context.check(
      "Names both inputs",
      context.canvas.querySelectorAll(".dashboard-trace-inputs li").length === 2,
    )
  },
)

export const FollowedAnInput = view(
  sampleDashboard(),
  [{ metric: "closedShare" }, { metric: "total" }],
  async (context) => {
    await resultIs("60")(context)
    context.check(
      "Offers a way back",
      context.canvas.querySelector("[aria-label='Back']") !== null,
    )
  },
)

export const TracingABar = view(
  sampleDashboard(),
  [{ metric: "byLabel", part: "bug" }],
  resultIs("32"),
)

export const TracingAWeek = view(
  sampleDashboard(),
  [{ metric: "perWeek", part: "2026-10-26" }],
  resultIs("12"),
)

export const NoValue = view(variations, [{ metric: "loop" }], async (context) => {
  const problem = await shown(context.canvas, ".dashboard-trace-problem")
  context.check("Says why", /worked out from itself/.test(problem.textContent ?? ""))
})

export const OpenedByClick = view(
  sampleDashboard(),
  [],
  async ({ canvas, press, check }) => {
    await shown(canvas, "[data-traced='open']")
    await press(/^Open, 13/)
    const result = await shown(canvas, "[data-trace-result]")
    check("Clicking a number opens its trace", result.textContent === "13")
    await press(/^Close$/)
    check(
      "Close hides the panel",
      canvas.querySelector("[data-dashboard-trace]") === null,
    )
  },
)

export const BlueTheme = view(
  { ...sampleDashboard(), theme: "blue" },
  [],
  async ({ canvas, check }) => {
    const root = await shown(canvas, "[data-dashboard]")
    check("Draws in blue", root.dataset.dashboardTheme === "blue")
  },
)

export const ColorTheme = view(
  { ...sampleDashboard(), theme: "color" },
  [],
  async ({ canvas, check }) => {
    const root = await shown(canvas, "[data-dashboard]")
    check("Draws in color", root.dataset.dashboardTheme === "color")
  },
)

export const SwitchedTheme = view(
  sampleDashboard(),
  [],
  async ({ canvas, press, check }) => {
    const root = await shown(canvas, "[data-dashboard]")
    await press(/^Theme: Ink/)
    await shown(document.body, "[data-value='color']")
    for (let tries = 0; tries < 50 && root.dataset.dashboardTheme !== "color"; tries++) {
      const items = document.querySelectorAll<HTMLElement>("[data-value='color']")
      items[items.length - 1]?.click()
      await new Promise((resolve) => setTimeout(resolve, 40))
    }
    for (let tries = 0; tries < 50 && root.dataset.dashboardTheme !== "color"; tries++)
      await new Promise((resolve) => setTimeout(resolve, 20))
    check("The theme menu repaints the charts", root.dataset.dashboardTheme === "color")
  },
)

export const FullSizeTrace = view(
  variations,
  [{ metric: "byLabel" }],
  async ({ canvas, press, check }) => {
    await shown(canvas, "[data-dashboard-trace]")
    await press(/^Show full size$/)
    const root = await shown(canvas, "[data-trace-full]")
    check("The trace takes the dashboard's place", root !== null)
    await press(/^Show beside the dashboard$/)
    check(
      "Restoring puts the dashboard back",
      canvas.querySelector("[data-trace-full]") === null &&
        canvas.querySelector("[data-dashboard-trace]") !== null,
    )
    await press(/^Show full size$/)
  },
)

export const Unreadable: State = {
  render: () => (
    <Frame>
      <DashboardArtifact
        text={'{"format":"nessa.dashboard/1","title":"Broken"}'}
        version="v1"
      />
    </Frame>
  ),
  play: async ({ canvas, check }) => {
    await shown(canvas, ".dashboard-unreadable")
    check("Names what is missing", /sources is not a list/.test(canvas.textContent ?? ""))
  },
}

export const InTheWindow = flow(desktop(), {
  "Opened the chat": (context) =>
    openChat(context, /Dashboard of open and closed issues/),
  "Opened the dashboard": async ({ press, find }) => {
    await press(/Nessa agent issues/)
    await find("[data-dashboard]")
  },
  "Traced a number": async ({ press, find }) => {
    await press(/^Closed share, 78%/)
    await find("[data-dashboard-trace]")
  },
  "Showed it full size": async ({ press, find }) => {
    await press(/^Show full size$/)
    await find("[data-trace-full]")
  },
})
