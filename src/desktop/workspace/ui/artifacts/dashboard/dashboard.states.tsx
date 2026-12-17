import { flow, type Feature, type PlayContext, type State } from "@nessalabs/lightbox"
import type { ComponentProps, ReactNode } from "react"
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

async function openedMenu(trigger: HTMLElement): Promise<string> {
  for (let tries = 0; tries < 150; tries++) {
    const id = trigger.getAttribute("aria-controls")
    if (id && trigger.getAttribute("aria-expanded") === "true") return id
    if (tries % 15 === 0)
      trigger.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, button: 0 }))
    await new Promise((resolve) => setTimeout(resolve, 20))
  }
  throw new Error("the theme menu never opened")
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
  extra: Partial<ComponentProps<typeof DashboardView>> = {},
): State {
  return {
    render: () => (
      <Frame>
        <DashboardView
          dashboard={dashboard}
          version="v1"
          initial={shownTargets}
          editedBy="Dashboard of open and closed issues"
          {...extra}
        />
      </Frame>
    ),
    play,
  }
}

const manyIssues: Dashboard = (() => {
  const base = sampleDashboard()
  const source = base.sources[0]
  if (!source) return base
  const rows = Array.from({ length: 10_000 }, (_, index) => {
    const row = source.rows[index % source.rows.length] ?? {}
    return { ...row, number: 10_000 - index }
  })
  return { ...base, title: "Ten thousand issues", sources: [{ ...source, rows }] }
})()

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
    [...canvas.querySelectorAll("[data-traced='loop']")].every(
      (dash) => dash.textContent === "–",
    ),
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
  context.check("Says why", /^Worked out from itself/.test(problem.textContent ?? ""))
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

export const SwitchedTheme = view(sampleDashboard(), [], async ({ canvas, check }) => {
  const root = await shown(canvas, "[data-dashboard]")
  const trigger = await shown(canvas, "[data-dashboard-theme-choice]")
  const menu = await shown(document.body, `[id="${await openedMenu(trigger)}"]`)
  const color = await shown(menu, "[data-value='color']")
  color.click()
  for (let tries = 0; tries < 50 && root.dataset.dashboardTheme !== "color"; tries++)
    await new Promise((resolve) => setTimeout(resolve, 20))
  check("The theme menu repaints the charts", root.dataset.dashboardTheme === "color")
})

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

export const DrilledIntoACard = view(sampleDashboard(), [], async ({ canvas, check }) => {
  const title = await shown(canvas, "[data-drill='byLabel']")
  title.click()
  await shown(canvas, "[data-trace-full]")
  check(
    "The card's rows fill the view as a table",
    canvas.querySelector("[data-rows-grid]") !== null,
  )
})

export const HoveredAWeek = view(sampleDashboard(), [], async ({ canvas, check }) => {
  const week = await shown(canvas, "[data-traced='perWeek:2026-10-26']")
  week.dispatchEvent(new PointerEvent("pointerover", { bubbles: true }))
  week.dispatchEvent(new PointerEvent("pointerenter"))
  const tip = await shown(canvas, ".dashboard-tip")
  check("Hovering a week shows its count", /12/.test(tip.textContent ?? ""))
})

export const TenThousandRows = view(
  manyIssues,
  [{ metric: "total" }],
  async ({ canvas, check }) => {
    const grid = await shown(canvas, "[data-rows-grid]")
    check(
      "Only the rows in view are drawn",
      grid.querySelectorAll("[role='rowgroup'] [role='row']").length > 0 &&
        grid.querySelectorAll("[role='rowgroup'] [role='row']").length < 60,
    )
  },
  { initialFull: true },
)

async function openSource(canvas: HTMLElement): Promise<HTMLElement> {
  const toggle = await shown(canvas, ".dashboard-foot-toggle")
  toggle.click()
  const note = await shown(canvas, ".dashboard-foot-note")
  note.scrollIntoView({ block: "end" })
  return note
}

export const SourceScript = view(sampleDashboard(), [], async ({ canvas, check }) => {
  const note = await openSource(canvas)
  check(
    "Names the script, how often it runs and when it last ran",
    /gh api/.test(note.textContent ?? "") &&
      /Every day · last Dec 17/.test(note.textContent ?? ""),
  )
  check(
    "Names the chat that edits it",
    /Dashboard of open and closed issues/.test(note.textContent ?? ""),
  )
})

export const SourceRefreshing = view(
  sampleDashboard(),
  [],
  async ({ canvas, check }) => {
    const note = await openSource(canvas)
    check("Says it is refreshing", /Running now/.test(note.textContent ?? ""))
  },
  { scriptStates: { issues: { kind: "running" } } },
)

export const SourceFailed = view(
  sampleDashboard(),
  [],
  async ({ canvas, check }) => {
    const note = await openSource(canvas)
    check("Says why the last run failed", /gh: HTTP 401/.test(note.textContent ?? ""))
  },
  { scriptStates: { issues: { kind: "failed", message: "gh: HTTP 401" } } },
)

export const StaticSource = view(
  (() => {
    const base = sampleDashboard()
    return {
      ...base,
      sources: base.sources.map((source) => ({ ...source, script: undefined })),
    }
  })(),
  [],
  async ({ canvas, check }) => {
    const note = await openSource(canvas)
    check("Says it does not refresh", /Does not refresh/.test(note.textContent ?? ""))
  },
)

export const DashOpensItsTrace = view(variations, [], async ({ canvas, check }) => {
  const dash = await shown(canvas, ".dashboard-summary [data-traced='loop']")
  check("The dash is a button", dash.tagName === "BUTTON" && dash.textContent === "–")
  dash.click()
  const problem = await shown(canvas, ".dashboard-trace-problem")
  check("Its trace says why", /^Worked out from itself/.test(problem.textContent ?? ""))
})

export const OpenedFromTheKeyboard = view(
  sampleDashboard(),
  [],
  async ({ canvas, key, check }) => {
    const open = await shown(canvas, "[data-traced='closedShare']")
    open.focus()
    await key("Enter", open)
    open.click()
    const panel = await shown(canvas, "[data-dashboard-trace] > *")
    check(
      "The trace appears without a fade",
      getComputedStyle(panel).animationName === "none",
    )
    panel.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, button: 0 }))
    check(
      "A pointer press inside the open trace does not fade it in again",
      getComputedStyle(panel).animationName === "none",
    )
  },
)

export const OpenedByPointer = view(
  sampleDashboard(),
  [],
  async ({ canvas, click, check }) => {
    await shown(canvas, "[data-traced='closedShare']")
    await click("[data-traced='closedShare']")
    const panel = await shown(canvas, "[data-dashboard-trace] > *")
    check(
      "A trace opened by a pointer fades in",
      matchMedia("(prefers-reduced-motion: reduce)").matches ||
        getComputedStyle(panel).animationName !== "none",
    )
  },
)

export const DonutWithoutValues = view(
  {
    ...variations,
    title: "A donut with numbers that cannot be worked out",
    summary: undefined,
    blocks: [
      {
        kind: "donut",
        title: "Closed and looped",
        metrics: ["closed", "loop"],
        center: "loop",
      },
    ],
  },
  [],
  async ({ canvas, check }) => {
    const dashes = await shown(canvas, ".dashboard-donut [data-traced='loop']")
    const all = [...canvas.querySelectorAll(".dashboard-donut [data-traced='loop']")]
    check(
      "The centre and the legend each show the dash as a traced button",
      dashes.tagName === "BUTTON" &&
        all.length === 2 &&
        all.every((dash) => dash.tagName === "BUTTON" && dash.textContent === "–"),
    )
  },
)

const manyFields: Dashboard = (() => {
  const fields = Object.fromEntries(
    Array.from({ length: 1_001 }, (_, index) => [`field${index}`, index]),
  )
  return {
    title: "A source with more fields than a grid shows",
    sources: [
      { id: "wide", name: "Wide rows", file: "wide.json", rows: [fields, fields] },
    ],
    metrics: [
      {
        id: "everything",
        label: "Every row",
        description: "Every row of the wide source.",
        source: "wide",
        format: "number",
        formula: { rows: {} },
      },
    ],
    blocks: [{ kind: "table", metric: "everything" }],
  }
})()

export const ManyFields = view(
  manyFields,
  [{ metric: "everything" }],
  async ({ canvas, check }) => {
    const cut = await shown(canvas, "[data-rows-grid-cut]")
    check(
      "The grid names the fields it leaves out",
      cut.textContent === "Showing the first 50 of 1,001 fields",
    )
    const grid = await shown(canvas, "[data-rows-grid]")
    grid.scrollLeft = grid.scrollWidth
    const header = await shown(
      canvas,
      "[data-rows-grid] [data-slot='virtual-table-header']",
    )
    const last = [...header.children].at(-1)
    check(
      "The last field it shows can be scrolled to",
      grid.scrollLeft > 0 &&
        last?.textContent === "field49" &&
        last.getBoundingClientRect().right <= grid.getBoundingClientRect().right + 1,
    )
  },
  { initialFull: true },
)

const overBudget: Dashboard = (() => {
  const base = sampleDashboard()
  return {
    ...base,
    title: "Past the budget",
    summary: "Issues per week since the year 1: {allTime}.",
    sources: [
      ...base.sources,
      {
        id: "spread",
        name: "Two far-apart issues",
        file: "spread.json",
        rows: [{ created: "0001-01-01" }, { created: "9999-12-31" }],
      },
    ],
    metrics: [
      ...base.metrics,
      {
        id: "allTime",
        label: "Opened per week, all time",
        description: "Every week from the first issue to the last.",
        source: "spread",
        format: "number",
        formula: { perWeek: { field: "created" } },
      },
    ],
    blocks: [{ kind: "trend", metric: "allTime" }],
  }
})()

export const PastTheBudget = view(overBudget, [], async ({ canvas, check }) => {
  const card = await shown(canvas, ".dashboard-card-problem")
  check(
    "The trend says why it has no line",
    /^Spans [\d,]+ weeks, more than the 1,000 a chart can show$/.test(
      card.textContent ?? "",
    ),
  )
  const dash = await shown(canvas, ".dashboard-summary [data-traced='allTime']")
  dash.click()
  const problem = await shown(canvas, ".dashboard-trace-problem")
  check("Its trace says why", /^Spans [\d,]+ weeks/.test(problem.textContent ?? ""))
})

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
  "Kept an unsent comment": async ({ press, find, type, has, check }) => {
    await press(/^Comments$/)
    await type("textarea[aria-label='Comment']", "Check the closed count")
    await press(/^Closed share, 78%/)
    check("No trace replaced the comment", !has("[data-dashboard-trace]"))
    const field = await find("textarea[aria-label='Comment']")
    check(
      "The comment is still there",
      field.getAttribute("aria-label") === "Comment" &&
        (field as HTMLTextAreaElement).value === "Check the closed count",
    )
  },
})
