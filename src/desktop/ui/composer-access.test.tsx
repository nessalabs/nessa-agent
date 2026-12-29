// @vitest-environment jsdom
import { listedModels } from "../../test/listed-models"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type { ComposerAccessModeValue } from "@nessa-ui/react/composer-access-mode"
import type { ComposerLayout } from "../model/composer-layout"
import { Composer, type ComposerAccess } from "./composer"

let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
})

afterEach(() => {
  host.remove()
})

async function shown(
  access: ComposerAccess | undefined,
  layout: ComposerLayout = "below",
) {
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <Composer
        layout={layout}
        page={false}
        onPageChange={() => {}}
        text=""
        onTextChange={() => {}}
        model={undefined}
        models={listedModels()}
        access={access}
      />,
    ),
  )
  const shield = host.querySelector<HTMLButtonElement>(".desktop-composer-access")
  const more = host.querySelector<HTMLButtonElement>(".desktop-composer-more")
  return { root, shield, more }
}

async function opened(menu: HTMLElement | null) {
  await act(async () => {
    menu?.focus()
    menu?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
  })
  return [...document.querySelectorAll<HTMLElement>('[role="menuitemradio"]')]
}

it("shows the owner's access, and says a refused change as its tooltip, marked", async () => {
  const words = "Access can’t change while the agent is working. Try again when it stops."
  const { root, shield } = await shown({
    value: "full-access",
    onChange: () => {},
    note: { tone: "warning", text: words },
  })
  expect(shield?.getAttribute("data-access-mode")).toBe("full-access")
  expect(shield?.disabled).toBe(false)
  expect(shield?.getAttribute("data-tooltip")).toBe(words)
  expect(shield?.getAttribute("aria-description")).toBe(words)
  expect(shield?.getAttribute("data-attention")).toBe("warning")
  expect(host.querySelector('.desktop-composer [role="status"]')).toBeNull()
  expect(host.querySelector(".desktop-composer-spoken")?.textContent).toBe(words)
  await act(async () => root.unmount())
})

it("says a neutral note without marking the shield", async () => {
  const { root, shield } = await shown({
    value: "ask-approval",
    onChange: () => {},
    note: { tone: "neutral", text: "Access is now Ask for approval." },
  })
  expect(shield?.getAttribute("data-tooltip")).toBe("Access is now Ask for approval.")
  expect(shield?.hasAttribute("data-attention")).toBe(false)
  await act(async () => root.unmount())
})

it("disables the shield, and says nothing, when no owner keeps the choice", async () => {
  const { root, shield } = await shown(undefined)
  expect(shield?.disabled).toBe(true)
  expect(host.querySelector(".desktop-composer-spoken")?.textContent).toBe("")
  await act(async () => root.unmount())
})

it("keeps a mode the model doesn't offer in the menu, but it can't be picked (ACCESS-002)", async () => {
  const picked: string[] = []
  const { root, shield } = await shown({
    value: "ask-approval",
    onChange: (value) => picked.push(value),
    unavailable: { "full-access": "Not on this model" },
  })
  const rows = await opened(shield)
  expect(rows.map((row) => [row.textContent, row.hasAttribute("data-disabled")])).toEqual(
    [
      ["Ask for approval", false],
      ["Auto approval", false],
      ["Full accessNot on this model", true],
    ],
  )
  await act(async () => rows[2]?.click())
  expect(picked).toEqual([])
  await act(async () => rows[1]?.click())
  expect(picked).toEqual(["auto-approval"])
  await act(async () => root.unmount())
})

it.each(["line", "rows"] as const)(
  "chooses access from +, and says it and its note there, with the model in the composer (%s)",
  async (layout) => {
    const picked: string[] = []
    const { root, shield, more } = await shown(
      {
        value: "full-access",
        onChange: (value) => picked.push(value),
        note: { tone: "warning", text: "Try again when it stops." },
      },
      layout,
    )
    expect(shield).toBeNull()
    expect(more?.getAttribute("aria-label")).toBe("More, full access is on")
    expect(more?.getAttribute("aria-description")).toBe("Try again when it stops.")
    expect(more?.getAttribute("data-attention")).toBe("warning")
    const rows = await opened(more)
    expect(
      rows.map((row) => [row.textContent, row.getAttribute("aria-checked")]),
    ).toEqual([
      ["Ask for approval", "false"],
      ["Auto approval", "false"],
      ["Full access", "true"],
    ])
    await act(async () => rows[0]?.click())
    expect(picked).toEqual(["ask-approval"])
    await act(async () => root.unmount())
  },
)

it("[COMPOSER-003|component|rises-when-turned-on] raises the shade when full access is turned on, never for a chat that already has it", async () => {
  vi.useFakeTimers()
  const seat = () => host.querySelector(".desktop-composer-seat")
  const root = createRoot(host)
  const render = (value: ComposerAccessModeValue) =>
    act(async () =>
      root.render(
        <Composer
          layout="below"
          page={false}
          text=""
          onTextChange={() => {}}
          model={undefined}
          models={listedModels()}
          access={{ value, onChange: (next) => void render(next) }}
        />,
      ),
    )
  try {
    await render("full-access")
    expect(seat()?.hasAttribute("data-full-access")).toBe(true)
    expect(seat()?.hasAttribute("data-rising")).toBe(false)
    await render("ask-approval")
    await render("full-access")
    expect(seat()?.hasAttribute("data-rising")).toBe(false)
    await render("ask-approval")
    const rows = await opened(host.querySelector(".desktop-composer-access"))
    await act(async () => rows[2]?.click())
    expect(seat()?.hasAttribute("data-full-access")).toBe(true)
    expect(seat()?.hasAttribute("data-rising")).toBe(true)
    await act(async () => vi.advanceTimersByTime(2000))
    expect(seat()?.hasAttribute("data-rising")).toBe(false)
  } finally {
    await act(async () => root.unmount())
    vi.useRealTimers()
  }
})
