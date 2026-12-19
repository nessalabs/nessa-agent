// @vitest-environment jsdom
import * as React from "react"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ComposerTray, type TrayApproval } from "./composer-tray"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let container: HTMLDivElement
let root: Root

beforeEach(() => {
  container = document.createElement("div")
  document.body.append(container)
  root = createRoot(container)
})

afterEach(() => {
  act(() => root.unmount())
  container.remove()
})

function render(props: Partial<React.ComponentProps<typeof ComposerTray>> = {}) {
  const onChoose = vi.fn()
  act(() => {
    root.render(<ComposerTray disabled={false} onChoose={onChoose} {...props} />)
  })
  return { onChoose }
}

function plus() {
  const button = container.querySelector<HTMLButtonElement>("button[aria-expanded]")
  if (!button) throw new Error("no + button")
  return button
}

function row(name: string) {
  const found = [
    ...container.querySelectorAll<HTMLButtonElement>("[role=dialog] button"),
  ].find((button) => button.textContent?.startsWith(name))
  if (!found) throw new Error(`no row ${name}`)
  return found
}

function click(element: HTMLElement) {
  act(() => element.click())
}

function key(name: string) {
  act(() => {
    document.dispatchEvent(new KeyboardEvent("keydown", { key: name, bubbles: true }))
  })
}

function tray() {
  return container.querySelector("[role=dialog]")
}

function approval(overrides: Partial<TrayApproval> = {}): TrayApproval {
  return {
    mode: "ask",
    modes: [
      {
        id: "ask",
        name: "Provider asks",
        description: "The provider asks where required.",
      },
      {
        id: "auto",
        name: "Automatic review",
        description: "The provider reviews actions.",
      },
      {
        id: "full",
        name: "Full access",
        description: "The provider uses its full preset.",
      },
    ],
    onChange: vi.fn(),
    ...overrides,
  }
}

it("opens a tray above the composer and closes it again from the same button", () => {
  render()
  expect(tray()).toBeNull()

  click(plus())
  expect(tray()).not.toBeNull()
  expect(plus().getAttribute("aria-expanded")).toBe("true")
  expect(document.activeElement).toBe(row("Add files"))

  click(plus())
  expect(tray()).toBeNull()
})

it("chooses files and closes", () => {
  const { onChoose } = render()
  click(plus())
  click(row("Add files"))

  expect(onChoose).toHaveBeenCalledOnce()
  expect(tray()).toBeNull()
})

it("keeps Add files unavailable while earlier files are still being read", () => {
  const { onChoose } = render({ disabled: true, onSignOut: vi.fn() })
  click(plus())

  expect(row("Add files").disabled).toBe(true)
  expect(onChoose).not.toHaveBeenCalled()
})

it("is only a files button, disabled with them, when there is nothing else to offer", () => {
  render({ disabled: true })
  expect(plus().disabled).toBe(true)
})

it("offers sign out when the surface has one", () => {
  const onSignOut = vi.fn()
  render({ onSignOut })
  click(plus())
  click(row("Sign out"))

  expect(onSignOut).toHaveBeenCalledOnce()
  expect(tray()).toBeNull()
})

it("opens the Nessa app from the tray and closes it", () => {
  const onOpenNessa = vi.fn()
  render({ onOpenNessa })
  expect(plus().getAttribute("aria-label")).toBe("More options")
  click(plus())
  click(row("Open Nessa app"))

  expect(onOpenNessa).toHaveBeenCalledOnce()
  expect(tray()).toBeNull()
  expect(document.activeElement).toBe(plus())
})

it("offers no Open Nessa app row where the surface cannot open the app", () => {
  render({ onSignOut: vi.fn() })
  click(plus())
  expect(
    [...container.querySelectorAll("[role=dialog] button")].some(
      (button) => button.textContent === "Open Nessa app",
    ),
  ).toBe(false)
})

function wrapper() {
  return plus().parentElement as HTMLElement
}

it("marks a tray opened by the pointer until a key is pressed in it", () => {
  render({ onOpenNessa: vi.fn() })
  act(() => {
    plus().dispatchEvent(new PointerEvent("pointerdown", { bubbles: true }))
    plus().click()
  })
  expect(tray()).not.toBeNull()
  expect(wrapper().hasAttribute("data-pointer-focus")).toBe(true)

  act(() => {
    row("Add files").dispatchEvent(
      new KeyboardEvent("keydown", { key: "Tab", bubbles: true }),
    )
  })
  expect(wrapper().hasAttribute("data-pointer-focus")).toBe(false)
})

it("forgets the pointer once focus leaves for elsewhere on the page", () => {
  const outside = document.createElement("textarea")
  container.append(outside)
  render({ onOpenNessa: vi.fn() })
  act(() => {
    plus().dispatchEvent(new PointerEvent("pointerdown", { bubbles: true }))
  })
  click(plus())
  click(row("Add files"))
  expect(wrapper().hasAttribute("data-pointer-focus")).toBe(true)

  act(() => {
    plus().dispatchEvent(
      new FocusEvent("focusout", { bubbles: true, relatedTarget: outside }),
    )
  })
  expect(wrapper().hasAttribute("data-pointer-focus")).toBe(false)
  outside.remove()
})

it("leaves a tray opened from the keyboard unmarked", () => {
  render({ onOpenNessa: vi.fn() })
  click(plus())
  expect(tray()).not.toBeNull()
  expect(wrapper().hasAttribute("data-pointer-focus")).toBe(false)
})

it("never scrolls sideways", () => {
  render()
  click(plus())
  expect(tray()?.classList.contains("overflow-x-hidden")).toBe(true)
})

it("shows no approval row until the gateway reports a mode", () => {
  render()
  click(plus())
  expect(tray()?.textContent).not.toContain("Tool approval")
})

it("lets the approval row take the tray over and changes the mode", () => {
  const choice = approval()
  render({ approval: choice })
  click(plus())
  expect(row("Tool approval").textContent).toBe("Tool approvalAsk")

  click(row("Tool approval"))
  expect(tray()?.textContent).not.toContain("Add files")
  const radios = container.querySelectorAll("[role=radio]")
  expect([...radios].map((radio) => radio.textContent)).toEqual(["Ask", "Auto", "Full"])
  expect([...radios].map((radio) => radio.getAttribute("aria-checked"))).toEqual([
    "true",
    "false",
    "false",
  ])

  click(row("Auto"))
  expect(choice.onChange).toHaveBeenCalledExactlyOnceWith("auto")
  expect(tray()?.textContent).toContain("Add files")
})

it("shows the committed mode and a pending recovery without allowing another change", () => {
  const choice = approval({
    disabled: true,
    status: "Recovery required: Auto",
  })
  render({ approval: choice })
  click(plus())
  expect(row("Tool approval").disabled).toBe(true)
  expect(row("Tool approval").textContent).toContain("Recovery required: Auto")
  expect(row("Tool approval").textContent).toContain("Ask")
})

it("does not ask to change to the mode already in force", () => {
  const choice = approval()
  render({ approval: choice })
  click(plus())
  click(row("Tool approval"))
  click(row("Ask"))

  expect(choice.onChange).not.toHaveBeenCalled()
})

it("hides the switch when the gateway offers only one fixed policy", () => {
  const choice = approval({ modes: approval().modes.slice(0, 1) })
  render({ approval: choice })
  click(plus())
  expect(tray()?.textContent).not.toContain("Tool approval")
  expect(container.querySelectorAll("[role=radio]")).toHaveLength(0)
})

it("steps back one page on Escape, then closes and returns focus to +", () => {
  render({ approval: approval() })
  click(plus())
  click(row("Tool approval"))

  key("Escape")
  expect(tray()?.textContent).toContain("Add files")

  key("Escape")
  expect(tray()).toBeNull()
  expect(document.activeElement).toBe(plus())
})

it("closes on a press outside it, but not on one inside", () => {
  render({ approval: approval() })
  click(plus())

  act(() => {
    row("Tool approval").dispatchEvent(new Event("pointerdown", { bubbles: true }))
  })
  expect(tray()).not.toBeNull()

  act(() => {
    document.body.dispatchEvent(new Event("pointerdown", { bubbles: true }))
  })
  expect(tray()).toBeNull()
})

function rect(top: number, left: number, width: number, height: number) {
  return DOMRect.fromRect({ x: left, y: top, width, height })
}

/** The tray inside a composer and its row, as the panel renders it. */
function renderInComposer() {
  act(() => {
    root.render(
      <div data-slot="pill-composer">
        <div data-slot="pill-composer-row">
          <ComposerTray disabled={false} onChoose={() => {}} />
        </div>
      </div>,
    )
  })
  const composer = container.querySelector<HTMLElement>('[data-slot="pill-composer"]')
  const row = container.querySelector<HTMLElement>('[data-slot="pill-composer-row"]')
  const wrapper = plus().parentElement
  if (!composer || !row || !wrapper) throw new Error("composer did not render")
  // The + sits in the row's bottom-left corner; the composer holds an
  // attachment strip above the row.
  wrapper.getBoundingClientRect = () => rect(560, 26, 36, 36)
  row.getBoundingClientRect = () => rect(550, 20, 380, 56)
  composer.getBoundingClientRect = () => rect(480, 20, 380, 126)
  return { composer }
}

it("rises clear of the whole composer, attachments included, when it has a box", () => {
  const { composer } = renderInComposer()
  composer.getClientRects = () => [rect(480, 20, 380, 126)] as unknown as DOMRectList
  click(plus())

  const style = (tray() as HTMLElement).style
  expect(style.bottom).toBe(`${596 - 480 + 10}px`)
  expect(style.left).toBe("-6px")
  expect(style.width).toBe("336px")
  // It grows out of +: the origin is the button's centre, 24 px in from the
  // tray's left and 108 px below its bottom (10 px gap, 80 px of attachments
  // and the row, 18 px down the button).
  expect(style.transformOrigin).toBe("24px calc(100% + 108px)")
})

it("shrinks back into + when it closes: drawn briefly, unnamed and inert", () => {
  vi.useFakeTimers()
  try {
    render()
    click(plus())
    const opened = tray()
    click(plus())
    expect(tray()).toBeNull()
    const leaving = container.querySelector<HTMLElement>(".nessa-composer-tray")
    // The same element, never unmounted and drawn again, so the page it
    // shows keeps its state through the exit.
    expect(leaving).toBe(opened)
    expect(leaving?.hasAttribute("data-leaving")).toBe(true)
    expect(leaving?.hasAttribute("inert")).toBe(true)
    expect(leaving?.getAttribute("aria-hidden")).toBe("true")
    // Reopened mid-exit: a live tray again, not the leaving one.
    click(plus())
    expect(tray()?.hasAttribute("data-leaving")).toBe(false)
    click(plus())
    act(() => vi.advanceTimersByTime(120))
    expect(container.querySelector(".nessa-composer-tray")).toBeNull()
  } finally {
    vi.useRealTimers()
  }
})

it("measures the row when the composer is unwrapped on a layout compositor", () => {
  const { composer } = renderInComposer()
  composer.getClientRects = () => [] as unknown as DOMRectList
  click(plus())

  const style = (tray() as HTMLElement).style
  expect(style.bottom).toBe(`${596 - 550 + 10}px`)
  expect(style.left).toBe("-6px")
})

function confirmPage() {
  return container.querySelector("[role=alertdialog]")
}

it("asks before turning full access on, with what it allows", () => {
  const choice = approval()
  render({ approval: choice })
  click(plus())
  click(row("Tool approval"))
  click(row("Full"))

  expect(choice.onChange).not.toHaveBeenCalled()
  expect(confirmPage()?.textContent).toContain("Turn on full access?")
  expect(confirmPage()?.textContent).toContain("without asking")
  // Focus lands on Cancel, so Enter backs out.
  expect(document.activeElement?.textContent).toBe("Cancel")

  click(row("Turn on"))
  expect(choice.onChange).toHaveBeenCalledExactlyOnceWith("full")
  expect(tray()?.textContent).toContain("Add files")
})

it("leaves the mode alone when the confirmation is cancelled or escaped", () => {
  const choice = approval()
  render({ approval: choice })
  click(plus())
  click(row("Tool approval"))
  click(row("Full"))
  click(row("Cancel"))

  expect(choice.onChange).not.toHaveBeenCalled()
  expect(container.querySelector("[role=radiogroup]")).not.toBeNull()

  click(row("Full"))
  key("Escape")
  expect(choice.onChange).not.toHaveBeenCalled()
  expect(container.querySelector("[role=radiogroup]")).not.toBeNull()
})

it("does not ask when leaving full access for a safer mode", () => {
  const choice = approval({ mode: "full" })
  render({ approval: choice })
  click(plus())
  click(row("Tool approval"))
  click(row("Ask"))

  expect(confirmPage()).toBeNull()
  expect(choice.onChange).toHaveBeenCalledExactlyOnceWith("ask")
})

it("names full access in red on the tray's own row too", () => {
  render({ approval: approval({ mode: "full" }) })
  click(plus())

  const value = [...row("Tool approval").querySelectorAll("span")].find(
    (span) => span.textContent === "Full",
  )
  expect(value?.className).toContain("text-destructive")
})

it("closes when focus moves to something else on the page, not when a page swap drops it", () => {
  const outside = document.createElement("button")
  document.body.append(outside)
  render({ approval: approval() })
  click(plus())
  const tool = row("Tool approval")

  act(() => {
    tool.dispatchEvent(new FocusEvent("focusout", { bubbles: true, relatedTarget: null }))
  })
  expect(tray()).not.toBeNull()

  act(() => {
    tool.dispatchEvent(
      new FocusEvent("focusout", { bubbles: true, relatedTarget: outside }),
    )
  })
  expect(tray()).toBeNull()
  outside.remove()
})

it("returns focus to + after Add files and Sign out", () => {
  render({ onSignOut: vi.fn() })
  click(plus())
  click(row("Add files"))
  expect(document.activeElement).toBe(plus())

  click(plus())
  click(row("Sign out"))
  expect(document.activeElement).toBe(plus())
})

it("puts focus where the person was on every page", () => {
  render({ approval: approval({ mode: "auto" }) })
  click(plus())
  click(row("Tool approval"))
  // The checked mode, not the back button.
  expect(document.activeElement?.getAttribute("aria-checked")).toBe("true")
  expect(document.activeElement?.textContent).toContain("Auto")

  key("Escape")
  expect(document.activeElement).toBe(row("Tool approval"))

  click(row("Tool approval"))
  click(row("Full"))
  click(row("Cancel"))
  expect(document.activeElement?.textContent).toContain("Full")
})

it("moves between the offered modes with the arrow keys, one tab stop for the group", () => {
  render({
    approval: approval({
      modes: approval().modes.filter((choice) => choice.id !== "auto"),
    }),
  })
  click(plus())
  click(row("Tool approval"))
  const group = container.querySelector<HTMLElement>("[role=radiogroup]")
  if (!group) throw new Error("no radiogroup")
  const arrow = (name: string) =>
    act(() => {
      document.activeElement?.dispatchEvent(
        new KeyboardEvent("keydown", { key: name, bubbles: true }),
      )
    })

  expect(
    [...group.querySelectorAll("[role=radio]")].map((radio) =>
      radio.getAttribute("tabindex"),
    ),
  ).toEqual(["0", "-1"])
  arrow("ArrowDown")
  // The gateway did not offer Automatic, so it is not a radio.
  expect(document.activeElement?.textContent).toContain("Full")
  arrow("ArrowDown")
  expect(document.activeElement?.textContent).toContain("Ask")
  arrow("End")
  expect(document.activeElement?.textContent).toContain("Full")
})

it("names + for everything it holds, and says it opens a dialog", () => {
  render({ approval: approval() })
  expect(plus().getAttribute("aria-label")).toBe("More options")
  expect(plus().getAttribute("aria-haspopup")).toBe("dialog")
})

it("describes the confirmation by its risks, and names each mode by its name alone", () => {
  render({ approval: approval() })
  click(plus())
  click(row("Tool approval"))
  const full = [...container.querySelectorAll("[role=radio]")].at(-1)
  const referenced = (element: Element | null | undefined, attribute: string) =>
    document.getElementById(element?.getAttribute(attribute) ?? "")
  expect(referenced(full, "aria-labelledby")?.textContent).toBe("Full")

  click(row("Full"))
  const risks = referenced(confirmPage(), "aria-describedby")
  expect(risks?.textContent).toContain("Edits and deletes files without asking")
  expect(row("Turn on").className).toContain("text-destructive-foreground")
})

it("falls back to its first page when approval goes away while another shows", () => {
  const choice = approval()
  render({ approval: choice })
  click(plus())
  click(row("Tool approval"))

  render({})
  expect(tray()?.textContent).toContain("Add files")
  expect(container.querySelector("[role=radiogroup]")).toBeNull()
})

it("rises from the row, over the draft, when the composer leaves no room above it", () => {
  const { composer } = renderInComposer()
  composer.getClientRects = () => [rect(480, 20, 380, 126)] as unknown as DOMRectList
  // An expanded composer: its top is the panel's top.
  composer.getBoundingClientRect = () => rect(0, 20, 380, 606)
  click(plus())

  const style = (tray() as HTMLElement).style
  expect(style.bottom).toBe(`${596 - 550 + 10}px`)
  expect(style.maxHeight).toBe(`${550 - 10 - 8}px`)
})

it("offers only attachments when nothing else is configured", () => {
  render({ disabled: false })
  expect(plus().getAttribute("aria-label")).toBe("Add attachment")
  click(plus())
  expect(tray()?.textContent).toBe("Add files")
})
