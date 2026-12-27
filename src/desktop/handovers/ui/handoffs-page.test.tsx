// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { selectFocusedSessionId } from "../../workspace/adapters/store/selectors"
import { workspaceActions } from "../../workspace/adapters/store/slice"
import { DEFAULT_CHANNEL_ID } from "../../workspace/model/gateway-id"
import type { WorkspaceIndex } from "../../workspace/model/workspace-index"
import { settle, testIndex } from "../../workspace/testing"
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

async function asked(index?: WorkspaceIndex) {
  const page = await handedWindow(root, () => <HandoffsPage />, index)
  await act(async () => {
    page.store.dispatch(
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
  return page
}

function withoutProjects(): WorkspaceIndex {
  const index = testIndex()
  const [channel] = index.channels
  return {
    ...index,
    channels: [{ ...channel, id: DEFAULT_CHANNEL_ID }],
    sessions: index.sessions.map((each) => ({ ...each, channelId: DEFAULT_CHANNEL_ID })),
  }
}

const button = (name: string) => {
  const found = [...document.querySelectorAll<HTMLElement>("button")].find(
    (each) => each.textContent === name,
  )
  if (!found) throw new Error(`no button ${name}`)
  return found
}

async function acceptOutsideProjects() {
  await act(async () => {
    button("Accept").dispatchEvent(
      new MouseEvent("pointerdown", { bubbles: true, cancelable: true, button: 0 }),
    )
  })
  const places = [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')]
  expect(places.length).toBeGreaterThan(1)
  expect(places[0]?.textContent).toBe("No project")
  await act(async () => places[0]?.click())
  await act(() => settle())
}

describe("the Handoffs page", () => {
  it("[HANDOVER-018|test|received-and-sent-in-one-place] asks as it opens, and lists what waits and what was sent, each with its answers", async () => {
    const { look, decline, accept, hear } = await asked()
    expect(look).toHaveBeenCalledTimes(1)
    await hear({ stage: "theirs" })
    const groups = [...document.querySelectorAll("[data-handoffs] section")]
    expect(groups.map((group) => group.getAttribute("aria-label"))).toEqual([
      "Received",
      "Sent",
    ])
    expect(groups[0]?.textContent).toMatch(/A chat.*maya · 2.* KB · 1m ago/u)
    expect(groups[1]?.textContent).toContain("Handed off to alex")
    await acceptOutsideProjects()
    await vi.waitFor(() => expect(accept).toHaveBeenCalledWith("i1", null))
    expect(groups[0]?.textContent).toContain("Codex isn’t set up on this computer.")
    await act(async () => button("Decline").click())
    expect(decline).toHaveBeenCalledWith("i1")
  })

  it("[HANDOVER-018|test|opens-by-itself-once-here] an accepted chat opens by itself once it is here, and not before", async () => {
    const { store, accept, hear } = await asked(withoutProjects())
    const front = () => selectFocusedSessionId(store.getState())
    const before = front()
    expect(before).not.toBe("c")
    accept.mockResolvedValue({ sessionId: "c", stays: null })
    await hear({ sessionId: "c", side: "received", stage: "arriving", username: "maya" })
    await act(async () => button("Accept").click())
    await vi.waitFor(() => expect(accept).toHaveBeenCalled())
    expect(front()).toBe(before)
    expect(document.body.textContent).toContain("Opening…")
    await hear({ sessionId: "c", side: "received", stage: "here", username: "maya" })
    expect(front()).toBe("c")
  })
})
