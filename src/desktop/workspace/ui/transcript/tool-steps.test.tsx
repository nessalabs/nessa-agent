// @vitest-environment jsdom
import { act } from "react"
import type { Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type { StepPart } from "../../model/transcript"
import { clockedRoot } from "./testing/clocked-root"
import { SiteIconProvider, type SiteIcon } from "./site-icon"
import { ToolSteps } from "./tool-steps"

let root: Root
let host: HTMLDivElement
let windowNow: number
const now = () => windowNow

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  window.matchMedia ??= ((query: string) => ({
    matches: false,
    media: query,
    addEventListener() {},
    removeEventListener() {},
  })) as unknown as typeof window.matchMedia
  host = document.createElement("div")
  document.body.append(host)
  root = clockedRoot(host, now)
  windowNow = T0 + 3000
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

const T0 = Date.UTC(2026, 9, 23, 9, 0, 0)

const steps: StepPart[] = [
  {
    kind: "step",
    step: "search",
    label: "ToolSearch",
    startedAtMs: T0,
    endedAtMs: T0 + 300,
  },
  {
    kind: "step",
    step: "search",
    label: "Search",
    detail: '"scroll"',
    startedAtMs: T0 + 400,
    endedAtMs: T0 + 900,
  },
  {
    kind: "step",
    step: "read",
    label: "Read",
    detail: "transcript.tsx",
    startedAtMs: T0 + 1000,
  },
]

const line = () => host.querySelector<HTMLButtonElement>("[data-slot=tool-trace-line]")
const rows = () => [
  ...host.querySelectorAll<HTMLButtonElement>("[data-slot=tool-trace-step]"),
]
const body = () =>
  host.querySelector<HTMLElement>(`[id="${line()?.getAttribute("aria-controls")}"]`)

it("[TRACE-002|component|time-asleep-is-not-work] times running calls on the window's own clock, not on a system clock that ran on while the computer slept", async () => {
  const asleep = 115 * 60_000
  const system = vi.spyOn(Date, "now").mockImplementation(() => windowNow + asleep)
  try {
    await act(async () => root.render(<ToolSteps steps={steps} />))
    expect(line()?.textContent).toContain("3.0s")
    expect(line()?.textContent).not.toContain("115m")
  } finally {
    system.mockRestore()
  }
})

it("is open while its turn runs, its last call at work", async () => {
  await act(async () => root.render(<ToolSteps steps={steps} />))
  expect(line()?.textContent).toContain("Working")
  expect(line()?.getAttribute("aria-expanded")).toBe("true")
  expect(body()?.hasAttribute("inert")).toBe(false)
  expect(rows().map((row) => row.dataset.status)).toEqual([
    "completed",
    "completed",
    "running",
  ])
  expect(rows()[1]?.textContent).toContain('"scroll"')
})

it("folds once its turn ends, and then opens and closes as the person chooses", async () => {
  await act(async () => root.render(<ToolSteps steps={steps} />))
  await act(async () => root.render(<ToolSteps steps={steps} settled />))
  expect(line()?.textContent).toContain("Ran 3 tools")
  expect(line()?.getAttribute("aria-expanded")).toBe("false")
  expect(body()?.hasAttribute("inert")).toBe(true)
  expect(rows().map((row) => row.dataset.status)).toEqual([
    "completed",
    "completed",
    "completed",
  ])

  await act(async () => line()?.click())
  expect(line()?.getAttribute("aria-expanded")).toBe("true")
  expect(body()?.hasAttribute("inert")).toBe(false)
  await act(async () => root.render(<ToolSteps steps={[...steps]} settled />))
  expect(line()?.getAttribute("aria-expanded")).toBe("true")

  await act(async () => line()?.click())
  expect(line()?.getAttribute("aria-expanded")).toBe("false")
})

it("opens a call's card to what it printed, and keeps a gateway status it was given", async () => {
  const ran: StepPart[] = [
    {
      kind: "step",
      step: "run",
      label: "Run",
      detail: "pnpm test",
      id: "call-1",
      status: "failed",
      startedAtMs: T0,
      endedAtMs: T0 + 2000,
      input: '{"command":"pnpm test"}',
      output: "1 test failed\n",
    },
  ]
  await act(async () => root.render(<ToolSteps steps={ran} settled />))
  await act(async () => line()?.click())
  const [row] = rows()
  expect(row?.dataset.status).toBe("failed")
  await act(async () => row?.click())
  expect(row?.getAttribute("aria-expanded")).toBe("true")
  const card = host.querySelector(`[id="${row?.getAttribute("aria-controls")}"]`)
  expect(card?.textContent).toContain("1 test failed")
  expect(card?.querySelectorAll("[role=tab]")).toHaveLength(2)
  expect(card?.querySelector("[role=tab][aria-selected=true]")?.textContent).toContain(
    "Output",
  )
})

const fetched: StepPart[] = [
  { kind: "step", step: "search", label: "Fetch", detail: "https://example.com/page" },
  { kind: "step", step: "read", label: "Read", detail: "transcript.tsx" },
]

it("asks the composed site icon for a step on a web page, with the kind's icon as its fallback", async () => {
  const asked: string[] = []
  const siteIcon: SiteIcon = ({ href, fallback }) => {
    asked.push(href)
    return <span data-site-icon={href}>{fallback}</span>
  }
  await act(async () =>
    root.render(
      <SiteIconProvider render={siteIcon}>
        <ToolSteps steps={fetched} settled />
      </SiteIconProvider>,
    ),
  )
  expect(asked).toEqual(["https://example.com/page"])
  const site = host.querySelector("[data-site-icon]")
  expect(site?.getAttribute("data-site-icon")).toBe("https://example.com/page")
  expect(site?.querySelector("svg")).not.toBeNull()
})

it("draws only the kind's icon, and fetches nothing, when no site icon is composed", async () => {
  await act(async () => root.render(<ToolSteps steps={fetched} settled />))
  expect(rows().map((row) => row.querySelectorAll("svg").length)).toEqual([1, 1])
  expect(host.querySelector("img")).toBeNull()
})

it("renders subagent steps nested under their parent step while open and hides them when folded", async () => {
  const withSubagent: StepPart[] = [
    {
      kind: "step",
      step: "run",
      label: "Agent",
      id: "agent-1",
      status: "running",
      startedAtMs: T0,
      steps: [
        {
          kind: "step",
          step: "read",
          label: "Read src/main.rs",
          id: "sub-1",
          status: "completed",
          startedAtMs: T0 + 100,
          endedAtMs: T0 + 200,
        },
        {
          kind: "step",
          step: "search",
          label: "Search references",
          id: "sub-2",
          status: "running",
          startedAtMs: T0 + 250,
        },
      ],
    },
  ]
  await act(async () => root.render(<ToolSteps steps={withSubagent} />))
  const nested = host.querySelector<HTMLElement>('[data-subagent-steps="agent-1"]')
  expect(nested).not.toBeNull()
  const nestedRows = [
    ...(nested?.querySelectorAll<HTMLButtonElement>("[data-slot=tool-trace-step]") ?? []),
  ]
  expect(nestedRows.map((row) => row.textContent)).toEqual([
    expect.stringContaining("Read src/main.rs"),
    expect.stringContaining("Search references"),
  ])
  expect(nestedRows.map((row) => row.dataset.status)).toEqual(["completed", "running"])

  await act(async () => root.render(<ToolSteps steps={withSubagent} settled />))
  expect(host.querySelector('[data-subagent-steps="agent-1"]')).toBeNull()
  await act(async () => line()?.click())
  expect(host.querySelector('[data-subagent-steps="agent-1"]')).not.toBeNull()
})

it("surfaces omitted subagent steps when stepsCut is true and steps are empty", async () => {
  const cutParent: StepPart[] = [
    {
      kind: "step",
      step: "run",
      label: "Agent",
      id: "agent-cut",
      status: "completed",
      stepsCut: true,
    },
  ]
  await act(async () => root.render(<ToolSteps steps={cutParent} settled />))
  await act(async () => line()?.click())
  const nested = host.querySelector<HTMLElement>('[data-subagent-steps="agent-cut"]')
  expect(nested).not.toBeNull()
  expect(nested?.textContent).toContain("subagent steps omitted")
})

it("keeps ToolTrace mounted when subagent steps arrive and handles duplicate parent ids", async () => {
  const withoutSubagent: StepPart[] = [
    {
      kind: "step",
      step: "run",
      label: "Explore repo",
      id: "agent-1",
      status: "running",
    },
  ]
  await act(async () => root.render(<ToolSteps steps={withoutSubagent} />))
  const beforeTrace = host.querySelector(".workspace-work")
  expect(beforeTrace).not.toBeNull()

  const withDuplicateParents: StepPart[] = [
    {
      kind: "step",
      step: "run",
      label: "Explore repo",
      id: "agent-1",
      status: "completed",
      steps: [
        {
          kind: "step",
          step: "read",
          label: "First attempt read",
          id: "sub-1",
          status: "completed",
        },
      ],
    },
    {
      kind: "step",
      step: "run",
      label: "Explore repo retry",
      id: "agent-1",
      status: "running",
      steps: [
        {
          kind: "step",
          step: "search",
          label: "Second attempt search",
          id: "sub-2",
          status: "running",
        },
      ],
    },
  ]
  await act(async () => root.render(<ToolSteps steps={withDuplicateParents} />))
  expect(host.querySelector(".workspace-work")).toBe(beforeTrace)
  const blocks = host.querySelectorAll('[data-subagent-steps="agent-1"]')
  expect(blocks).toHaveLength(2)
  expect(blocks[0]?.textContent).toContain("First attempt read")
  expect(blocks[1]?.textContent).toContain("Second attempt search")
})

it("preserves subagent disclosure state when earlier steps are prepended before a stable parent id", async () => {
  const parent: StepPart = {
    kind: "step",
    step: "run",
    label: "Explore repo",
    id: "agent-stable",
    status: "completed",
    steps: [
      {
        kind: "step",
        step: "read",
        label: "Read file",
        id: "sub-1",
        status: "completed",
      },
    ],
  }
  await act(async () => root.render(<ToolSteps steps={[parent]} />))
  const subToggle = () =>
    host.querySelector<HTMLButtonElement>(
      '[data-subagent-steps="agent-stable"] .workspace-subagent-work [data-slot=tool-trace-line]',
    )
  expect(subToggle()?.getAttribute("aria-expanded")).toBe("true")
  await act(async () => subToggle()?.click())
  expect(subToggle()?.getAttribute("aria-expanded")).toBe("false")

  const prepended: StepPart = {
    kind: "step",
    step: "read",
    label: "Earlier step",
    id: "earlier-0",
    status: "completed",
  }
  await act(async () => root.render(<ToolSteps steps={[prepended, parent]} />))
  expect(subToggle()?.getAttribute("aria-expanded")).toBe("false")
})
