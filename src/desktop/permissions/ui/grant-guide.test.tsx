// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it } from "vitest"
import type { GuideView } from "../../../host"
import { DropTarget, GuideCard } from "./grant-guide"

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(() => {
  act(() => root.unmount())
  host.remove()
})

const view = (overrides: Partial<GuideView>): GuideView => ({
  attempt: 1,
  permission: "screen-recording",
  stage: "waiting",
  target: "hidden",
  isPlaced: true,
  ...overrides,
})

function pointer(type: string, init: { x: number; y: number; buttons: number }) {
  const event = new MouseEvent(type, {
    bubbles: true,
    clientX: init.x,
    clientY: init.y,
    buttons: init.buttons,
    button: 0,
  })
  return event
}

function badgeOf(root: HTMLElement): Element {
  const badge = root.querySelector(".grant-chip")
  if (!badge) throw new Error("no Nessa pill")
  return badge
}

describe("GuideCard", () => {
  it("starts the native drag once a press on the Nessa pill travels", () => {
    let drags = 0
    act(() =>
      root.render(
        <GuideCard
          app="Nessa"
          view={view({})}
          paint={() => null}
          onDrag={() => drags++}
          onClose={() => {}}
        />,
      ),
    )
    const badge = badgeOf(host)
    act(() => {
      badge.dispatchEvent(pointer("pointerdown", { x: 10, y: 10, buttons: 1 }))
      badge.dispatchEvent(pointer("pointermove", { x: 11, y: 11, buttons: 1 }))
    })
    expect(drags).toBe(0)
    act(() => {
      badge.dispatchEvent(pointer("pointermove", { x: 20, y: 20, buttons: 1 }))
      badge.dispatchEvent(pointer("pointermove", { x: 30, y: 30, buttons: 1 }))
    })
    expect(drags).toBe(1)
  })

  it("[PERMGRANT-015|test|picture-ready-on-press] has the picture painted at the press, before the drag", () => {
    const steps: string[] = []
    act(() =>
      root.render(
        <GuideCard
          app="Nessa"
          view={view({})}
          paint={(chip) => {
            steps.push(chip.textContent ?? "")
            return { png: "painted", width: 120, height: 72 }
          }}
          onDrag={(picture) => steps.push(`drag ${picture?.png}`)}
          onClose={() => {}}
        />,
      ),
    )
    const badge = badgeOf(host)
    act(() => {
      badge.dispatchEvent(pointer("pointerdown", { x: 10, y: 10, buttons: 1 }))
    })
    expect(steps).toEqual(["Nessa"])
    act(() => {
      badge.dispatchEvent(pointer("pointermove", { x: 20, y: 20, buttons: 1 }))
    })
    expect(steps).toEqual(["Nessa", "drag painted"])
  })

  it("[PERMGRANT-014|test|the-helper-is-named] carries the app the permission is for", () => {
    act(() =>
      root.render(
        <GuideCard
          app="Nessa"
          view={view({ permission: "messages" })}
          paint={() => null}
          onDrag={() => {}}
          onClose={() => {}}
        />,
      ),
    )
    expect(badgeOf(host).textContent).toBe("Nessa Messages")
    expect(host.textContent).toContain("Drag Nessa Messages into the list above")
  })

  it("empties the holder while dragging and settles the pill when it comes back", () => {
    const card = (stage: GuideView["stage"]) => (
      <GuideCard
        app="Nessa"
        view={view({ stage })}
        paint={() => null}
        onDrag={() => {}}
        onClose={() => {}}
      />
    )
    act(() => root.render(card("waiting")))
    expect(badgeOf(host).getAttribute("data-settle")).toBeNull()
    act(() => root.render(card("dragging")))
    expect(host.querySelector(".grant-slot")?.getAttribute("data-empty")).toBe("true")
    act(() => root.render(card("waiting")))
    expect(host.querySelector(".grant-slot")?.getAttribute("data-empty")).toBeNull()
    expect(badgeOf(host).getAttribute("data-settle")).toBe("a")
    act(() => root.render(card("dragging")))
    act(() => root.render(card("dropped")))
    expect(badgeOf(host).getAttribute("data-settle")).toBe("b")
  })

  it("says to reopen Nessa after the drop for Screen Recording", () => {
    act(() =>
      root.render(
        <GuideCard
          app="Nessa"
          view={view({ stage: "dropped" })}
          paint={() => null}
          onDrag={() => {}}
          onClose={() => {}}
        />,
      ),
    )
    expect(host.textContent).toContain("Reopen Nessa")
  })

  it("does not drag while the badge is already in flight", () => {
    let drags = 0
    act(() =>
      root.render(
        <GuideCard
          app="Nessa"
          view={view({ stage: "dragging" })}
          paint={() => null}
          onDrag={() => drags++}
          onClose={() => {}}
        />,
      ),
    )
    const badge = badgeOf(host)
    act(() => {
      badge.dispatchEvent(pointer("pointerdown", { x: 10, y: 10, buttons: 1 }))
      badge.dispatchEvent(pointer("pointermove", { x: 40, y: 40, buttons: 1 }))
    })
    expect(drags).toBe(0)
  })
})

describe("DropTarget", () => {
  it("draws nothing when hidden and Drop here while dragging", () => {
    act(() => root.render(<DropTarget view={view({ target: "hidden" })} />))
    expect(host.textContent).toBe("")
    act(() =>
      root.render(<DropTarget view={view({ stage: "dragging", target: "hot" })} />),
    )
    expect(host.querySelector(".grant-target")?.getAttribute("data-target")).toBe("hot")
    expect(host.textContent).toBe("Drop here")
  })
})
