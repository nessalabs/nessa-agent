// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { workspaceActions } from "../../workspace/adapters/store/slice"
import { settle } from "../../workspace/testing"
import { handedWindow } from "../../workspace/ui/handover/testing/handed-window"
import HandoffsPage from "./handoffs-page"

let root: Root
let host: HTMLDivElement
beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

describe("the Handoffs page", () => {
  it("[HANDOVER-018|test|received-and-sent-in-one-place] asks as it opens, and lists what waits and what was sent, each with its answers", async () => {
    const { store, look, decline, accept, hear } = await handedWindow(root, () => (
      <HandoffsPage />
    ))
    expect(look).toHaveBeenCalledTimes(1)
    await hear({ stage: "theirs" })
    await act(async () => {
      store.dispatch(
        workspaceActions.handoverAsksHeard({
          asks: {
            isSignedIn: true,
            trouble: null,
            items: [
              {
                invitationId: "i1",
                username: "maya",
                title: "A chat",
                bytes: 2048,
                askedAtMs: 0,
              },
            ],
          },
        }),
      )
    })
    const groups = [...document.querySelectorAll("[data-handoffs] section")]
    expect(groups.map((group) => group.getAttribute("aria-label"))).toEqual([
      "Received",
      "Sent",
    ])
    expect(groups[0]?.textContent).toMatch(/A chat.*maya · 2.* KB · 1m ago/u)
    expect(groups[1]?.textContent).toContain("Handed off to alex")
    const [declines, accepts] = [
      ...(groups[0]?.querySelectorAll<HTMLElement>("button") ?? []),
    ]
    await act(async () => {
      accepts?.dispatchEvent(
        new MouseEvent("pointerdown", { bubbles: true, cancelable: true, button: 0 }),
      )
    })
    const places = [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')]
    expect(places.length).toBeGreaterThan(1)
    expect(places[0]?.textContent).toBe("No project")
    await act(async () => places[0]?.click())
    await act(() => settle())
    await vi.waitFor(() => expect(accept).toHaveBeenCalledWith("i1", null))
    expect(groups[0]?.textContent).toContain("Codex isn’t set up on this computer.")
    await act(async () => declines?.click())
    expect(decline).toHaveBeenCalledWith("i1")
  })
})
