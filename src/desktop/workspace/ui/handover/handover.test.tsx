// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { askToHandOff, forkSession } from "../../adapters/store/commands"
import { selectMovesAway, selectTakesMessages } from "../../adapters/store/selectors"
import { moveChat } from "../../adapters/store/chat-move-commands"
import {
  acceptHandover,
  declineHandover,
  handOff,
  notAnswered,
} from "../../adapters/store/handover-commands"
import { workspaceActions } from "../../adapters/store/slice"
import type { Handover, HandoverAsks } from "../../model/handover"
import { settle } from "../../testing"
import { HandoverBar } from "./handover-bar"
import { HandoverDialogHost } from "./handover-dialog-host"
import { handedWindow } from "./testing/handed-window"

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

const shown = () =>
  handedWindow(root, (sessionId) => (
    <>
      <HandoverBar sessionId={sessionId} />
      <HandoverDialogHost />
    </>
  ))

const find = (selector: string) => document.querySelector<HTMLElement>(selector)
const press = async (selector: string) => {
  const target = find(selector)
  if (!target) throw new Error(`no ${selector}`)
  await act(async () => target.click())
  await act(() => settle())
}

describe("a chat that is handed over", () => {
  it("[HANDOVER-016|test|a-bar-with-its-one-step] says where it stands with the one step there is, and is neither forked nor moved", async () => {
    const { store, sessionId, end, hear } = await shown()
    await hear({ stage: "asked" })
    expect(find("[data-handover-bar]")?.textContent).toBe("Waiting for alexCancel")
    expect(selectTakesMessages(store.getState(), sessionId)).toBe(false)
    expect(selectMovesAway(store.getState(), sessionId)).toBe(false)
    expect(await store.dispatch(forkSession({ sessionId, initiator: "person" }))).toBe(
      "not-asked",
    )
    await press("[data-handover-bar] button")
    expect(end).toHaveBeenCalledWith(sessionId, "cancel")
    await hear({ stage: "returning" })
    expect(find("[data-handover-bar]")?.textContent).toBe("Coming back…")
  })

  it("[HANDOVER-016|test|taking-back-says-what-is-left-out] taking it back first says that the other person’s messages are left out", async () => {
    const { sessionId, end, hear } = await shown()
    await hear({ stage: "theirs" })
    await press("[data-handover-bar] button")
    await vi.waitFor(() => expect(find("[data-take-back]")).not.toBe(null))
    expect(find("[data-handover-dialog]")?.textContent).toContain(
      "What alex wrote is left out.",
    )
    expect(end).not.toHaveBeenCalled()
    await press("[data-take-back]")
    expect(end).toHaveBeenCalledWith(sessionId, "take_back")
  })

  it("[HANDOVER-019|test|a-refused-step-says-why-on-the-bar] a step that did nothing says why under the standing", async () => {
    const { end, hear } = await shown()
    end.mockResolvedValue("Nessa Cloud can’t be reached")
    await hear({ stage: "asked" })
    await press("[data-handover-bar] button")
    expect(find("[data-handover-bar]")?.textContent).toContain(
      "Nessa Cloud can’t be reached.",
    )
  })
})

describe("a step without an answer", () => {
  const lost = new Error("the connection closed")
  let logged: ReturnType<typeof vi.spyOn>
  beforeEach(() => {
    logged = vi.spyOn(console, "error").mockImplementation(() => {})
  })
  afterEach(() => logged.mockRestore())

  it("[HANDOVER-019|test|no-answer-is-looked-up] looks where the chat stands: done counts as done, and otherwise nothing is claimed", async () => {
    const { store, sessionId, start, read, hear } = await shown()
    start.mockRejectedValue(lost)
    const send = () => store.dispatch(handOff({ sessionId, username: "alex" }))
    expect(await send()).toBe(notAnswered)
    await hear({ stage: "asked" })
    read.mockResolvedValue([
      store.getState().workspace.handover.chats[sessionId] as Handover,
    ])
    expect(await send()).toBe(null)
    await hear({ stage: "asked", username: "maya" })
    read.mockResolvedValue([
      store.getState().workspace.handover.chats[sessionId] as Handover,
    ])
    expect(await send()).toBe(notAnswered)
  })

  const waits: HandoverAsks = {
    isSignedIn: true,
    trouble: null,
    items: [
      { invitationId: "i1", username: "maya", title: null, bytes: 1, askedAtMs: 0 },
    ],
  }

  it("a cancel that didn’t happen isn’t taken for one because the other person accepted", async () => {
    const { store, sessionId, end, read, hear } = await shown()
    end.mockRejectedValue(lost)
    await hear({ stage: "theirs" })
    read.mockResolvedValue([
      store.getState().workspace.handover.chats[sessionId] as Handover,
    ])
    await hear({ stage: "asked" })
    await press("[data-handover-bar] button")
    expect(find("[data-handover-bar]")?.textContent).toContain(notAnswered)
  })

  it("an acceptance is asked for again, by its invitation", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {})
    const { store, accept } = await shown()
    const take = () =>
      store.dispatch(acceptHandover({ invitationId: "i1", projectId: null }))
    accept.mockRejectedValueOnce(lost)
    accept.mockResolvedValueOnce({ sessionId: "new", stays: null })
    expect(await take()).toBe("new")
    accept.mockRejectedValue(lost)
    expect(await take()).toBe(null)
    expect(store.getState().workspace.handover.answers.i1?.said).toBe(notAnswered)
    warn.mockRestore()
  })

  it("a decline counts once the invitation is no longer listed", async () => {
    const { store, decline, look } = await shown()
    const hears = (asks: HandoverAsks) => {
      store.dispatch(workspaceActions.handoverAsksHeard({ asks }))
    }
    const said = () => store.getState().workspace.handover.answers.i1?.said
    decline.mockRejectedValue(lost)
    hears(waits)
    await store.dispatch(declineHandover("i1"))
    expect(said()).toBe(notAnswered)
    look.mockImplementation(async () => hears({ ...waits, items: [] }))
    await store.dispatch(declineHandover("i1"))
    expect(said()).toBeUndefined()
  })
})

describe("a chat that changes hands while something is open", () => {
  it("the question to take it back goes once there is nothing to take back", async () => {
    const { hear } = await shown()
    await hear({ stage: "theirs" })
    await press("[data-handover-bar] button")
    await vi.waitFor(() => expect(find("[data-take-back]")).not.toBe(null))
    await hear({ stage: "returning" })
    await vi.waitFor(() => expect(find("[data-take-back]")).toBe(null))
  })

  it("[HANDOVER-016|test|only-an-open-chat-is-moved] it isn’t moved to another machine", async () => {
    const { store, sessionId, hear } = await shown()
    await hear({ stage: "theirs" })
    store.dispatch(moveChat({ sessionId, to: "cloud" }))
    expect(store.getState().workspace.chatMoves).toEqual({})
  })
})

describe("the Hand off dialog", () => {
  it("[HANDOVER-011|test|the-dialog-says-what-goes] says what goes before it goes, keeps a refused username with the reason, and closes once asked", async () => {
    const { store, sessionId, start } = await shown()
    start.mockResolvedValueOnce("nobody on Nessa is called cyd")
    await act(async () => {
      store.dispatch(askToHandOff({ sessionId, asks: "hand-off" }))
    })
    await vi.waitFor(() => expect(find("[data-handover-dialog]")).not.toBe(null))
    const dialog = () => find("[data-handover-dialog]")
    expect(dialog()?.textContent).toContain("The chat and its messages. Files stay here.")
    const send = async (name: string) => {
      const field = dialog()?.querySelector("input")
      if (!field) throw new Error("no username field")
      await act(async () => {
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
          field,
          name,
        )
        field.dispatchEvent(new Event("input", { bubbles: true }))
      })
      await act(async () => dialog()?.querySelector("form")?.requestSubmit())
      await act(() => settle())
    }
    await send("cyd")
    expect(dialog()?.textContent).toContain("Nobody on Nessa is called cyd.")
    await send("@alex")
    expect(start).toHaveBeenLastCalledWith(sessionId, "alex")
    expect(dialog()).toBe(null)
  })
})
