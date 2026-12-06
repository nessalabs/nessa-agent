// @vitest-environment jsdom
import { act, useState } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type { LimitChange } from "../model/limit-editor"
import type { CostLimit, LimitScope } from "../model/limits"
import type { UsageGrouping } from "../model/usage-summary"
import type { UsageWindowId } from "../model/usage-window"
import { CostLimitLine } from "./cost-limit-line"
import { useLimitEditor } from "./limit-editor"
import { stubPopover } from "./popover-stub"
import { UsageView, type UsageViewRow } from "./usage-view"

let root: Root
let host: HTMLDivElement
let restore: () => void
beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  restore = stubPopover()
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  restore()
})

const dollars = (amount: number) => amount * 1_000_000
const design: LimitScope = { kind: "team", id: "design" }
const resets = Date.UTC(2027, 0, 1)

const limits: readonly CostLimit[] = [
  {
    scope: design,
    period: "month",
    limitMicros: dollars(400),
    spentMicros: dollars(212.4),
    periodEndMs: resets,
  },
  {
    scope: design,
    period: "day",
    limitMicros: dollars(10),
    spentMicros: dollars(9),
    periodEndMs: Date.UTC(2026, 11, 7),
  },
  {
    scope: { kind: "team", id: "growth" },
    period: "month",
    limitMicros: dollars(150),
    spentMicros: dollars(150),
    periodEndMs: resets,
  },
]

const counts = { chats: 4, created: 2, closed: 1 }
const rows: readonly UsageViewRow[] = [
  {
    key: "team:design",
    kind: "team",
    id: "design",
    name: "Design",
    opens: true,
    limitScope: design,
    costMicros: dollars(212.4),
    ...counts,
  },
  {
    key: "team:growth",
    kind: "team",
    id: "growth",
    name: "Growth",
    opens: true,
    limitScope: { kind: "team", id: "growth" },
    costMicros: dollars(150),
    ...counts,
  },
  {
    key: "team:platform",
    kind: "team",
    id: "platform",
    name: "Platform",
    opens: true,
    limitScope: { kind: "team", id: "platform" },
    costMicros: dollars(90),
    ...counts,
  },
]

function Harness({
  onChange,
  onOpenTeam,
}: {
  onChange: (change: LimitChange) => Promise<void>
  onOpenTeam: (teamId: string | undefined) => void
}) {
  const [windowId, setWindowId] = useState<UsageWindowId>("month")
  const [grouping, setGrouping] = useState<UsageGrouping>("team")
  const editor = useLimitEditor({
    limits,
    nameOf: (scope) => ("id" in scope ? scope.id : "Nessa Labs"),
    onChange,
  })
  return (
    <>
      <UsageView
        window={windowId}
        onWindow={setWindowId}
        grouping={grouping}
        onGrouping={setGrouping}
        team={undefined}
        onOpenTeam={onOpenTeam}
        scope={{ kind: "organization" }}
        scopeName="Nessa Labs"
        today="2026-12-06"
        failure={undefined}
        summary={{
          kind: "read",
          value: {
            total: { costMicros: dollars(452.4), chats: 12, created: 6, closed: 3 },
            rows,
            complete: true,
          },
        }}
        days={{ kind: "read", value: [{ day: "2026-12-06", costMicros: dollars(40) }] }}
        limits={limits}
        busy={editor.sending}
        onLimit={editor.open}
      />
      {editor.element}
    </>
  )
}

async function show(
  onChange: (change: LimitChange) => Promise<void> = async () => {},
  onOpenTeam: (teamId: string | undefined) => void = () => {},
) {
  await act(async () =>
    root.render(<Harness onChange={onChange} onOpenTeam={onOpenTeam} />),
  )
}

function cell(id: string): HTMLButtonElement {
  const found = host.querySelector<HTMLButtonElement>(
    `[data-usage-row="${id}"] [data-cost-limit]`,
  )
  if (!found) throw new Error(`no limit cell for ${id}`)
  return found
}

async function type(input: HTMLInputElement, value: string) {
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
  await act(async () => {
    setter?.call(input, value)
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })
}

it("[USAGE-003|test|quiet-limit-cell] a limit cell says only its share", async () => {
  await show()
  expect(cell("design").textContent).toBe("90%")
  expect(cell("growth").textContent).toBe("100%")
  expect(host.querySelector('[data-usage-row] [role="meter"]')).toBeNull()
  expect(cell("platform").textContent).toBe("Set limit")
  expect(host.querySelector("[data-usage]")?.textContent).not.toContain("$400")
})

it("[USAGE-003|test|editor-shows-detail] the editor shows the amount, the spend and the reset day", async () => {
  await show()
  await act(async () => cell("growth").click())
  const editor = document.querySelector("[data-usage-editor]")
  expect(editor?.querySelector("[data-usage-editor-detail]")?.textContent).toBe(
    "$150.00 of $150 a month · resets Jan 1",
  )
  expect(
    editor?.querySelector<HTMLInputElement>('input[aria-label="Limit in dollars"]')
      ?.value,
  ).toBe("150")
})

it("Save sends the typed amount for the scope and period shown", async () => {
  const sent: LimitChange[] = []
  await show(async (change) => {
    sent.push(change)
  })
  await act(async () => cell("platform").click())
  const editor = document.querySelector("[data-usage-editor]")
  const input = editor?.querySelector<HTMLInputElement>(
    'input[aria-label="Limit in dollars"]',
  )
  if (!input) throw new Error("no amount field")
  await type(input, "12.5x")
  const save = [...(editor?.querySelectorAll("button") ?? [])].find(
    (each) => each.textContent === "Save",
  )
  expect(save?.disabled).toBe(true)
  await type(input, "12.50")
  await act(async () => save?.click())
  expect(sent).toEqual([
    {
      kind: "set",
      scope: { kind: "team", id: "platform" },
      period: "month",
      limitMicros: 12_500_000,
    },
  ])
})

it("[USAGE-004|test|one-button-filters] the period and the grouping are one button each, naming the choice", async () => {
  await show()
  const period = host.querySelector("[data-usage-window]")
  const grouping = host.querySelector("[data-usage-grouping]")
  expect(period?.tagName).toBe("BUTTON")
  expect(period?.textContent).toBe("This month")
  expect(grouping?.tagName).toBe("BUTTON")
  expect(grouping?.textContent).toBe("Teams")
  expect(host.textContent).not.toContain("Last month")
  expect(host.textContent).not.toContain("People")
  expect(host.querySelector('[role="radiogroup"], [role="tablist"]')).toBeNull()
})

it("[USAGE-005|test|team-opens-people] a team row opens that team's people", async () => {
  const opened = vi.fn()
  await show(undefined, opened)
  const open = host.querySelector<HTMLButtonElement>(
    '[data-usage-row="design"] .usage-row-open',
  )
  await act(async () => open?.click())
  expect(opened).toHaveBeenCalledWith("design")
})

it("[USAGE-007|test|chat-line] the line names whose limit it was and offers Change limit only when given", async () => {
  const change = vi.fn()
  await act(async () =>
    root.render(
      <>
        <CostLimitLine kind="team" name="Growth" onChange={change} />
        <CostLimitLine kind="person" />
      </>,
    ),
  )
  const [team, person] = [...host.querySelectorAll("[data-usage-stop]")]
  expect(team?.querySelector("span")?.textContent).toBe("Growth reached its cost limit.")
  expect(team?.textContent).not.toContain("$")
  await act(async () => team?.querySelector("button")?.click())
  expect(change).toHaveBeenCalledOnce()
  expect(person?.textContent).toBe("You reached your cost limit.")
})
