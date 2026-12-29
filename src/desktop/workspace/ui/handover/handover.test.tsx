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
import { keyless } from "./testing/keyless"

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
  const dialog = () => find("[data-handover-dialog]")
  const open = async ({ store, sessionId }: Awaited<ReturnType<typeof shown>>) => {
    await act(async () => {
      store.dispatch(askToHandOff({ sessionId, asks: "hand-off" }))
    })
    await vi.waitFor(() => expect(dialog()).not.toBe(null))
  }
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

  it("[HANDOVER-011|test|the-dialog-says-what-goes] says what goes before it goes, keeps a refused username with the reason, and closes once asked", async () => {
    const page = await shown()
    page.start.mockResolvedValueOnce("nobody on Nessa is called cyd")
    await open(page)
    expect(dialog()?.textContent).toContain("The chat and its messages. Files stay here.")
    await send("cyd")
    expect(dialog()?.textContent).toContain("Nobody on Nessa is called cyd.")
    await send("@alex")
    expect(page.start).toHaveBeenLastCalledWith(page.sessionId, "alex")
    expect(dialog()).toBe(null)
  })

  it("[HANDOVER-020|test|handing-off-opens-the-key] makes the account key first when there is none, and then asks", async () => {
    const { accountKey, around } = keyless({ hasRecoveryCode: true })
    const page = await handedWindow(root, () => around(<HandoverDialogHost />))
    const kinds: string[] = []
    page.start.mockImplementation(async () => {
      kinds.push((await accountKey.standing()).kind)
      return null
    })
    await open(page)
    await send("alex")
    const understands = () =>
      [...document.querySelectorAll("button")].find(
        (each) => each.textContent === "I understand",
      )
    await vi.waitFor(() => expect(understands()).toBeDefined())
    await act(async () => understands()?.click())
    await vi.waitFor(() => expect(dialog()).toBe(null))
    expect(page.start.mock.calls).toEqual([[page.sessionId, "alex"]])
    expect(kinds).toEqual(["open"])
  })

  it("[HANDOVER-020|test|a-key-put-off-sends-nothing] sends nothing when the key is put off, and keeps the username", async () => {
    const { around } = keyless({ hasRecoveryCode: false })
    const page = await handedWindow(root, () => around(<HandoverDialogHost />))
    await open(page)
    await send("alex")
    const cancel = () =>
      [...document.querySelectorAll<HTMLElement>("[role=dialog]")]
        .filter((each) => each !== dialog() && !each.contains(dialog()))
        .flatMap((each) => [...each.querySelectorAll("button")])
        .find((each) => each.textContent === "Cancel")
    await vi.waitFor(() => expect(cancel()).toBeDefined())
    expect(dialog()?.textContent).toContain("Waiting for your key…")
    await act(async () => cancel()?.click())
    await act(() => settle())
    expect(page.start).not.toHaveBeenCalled()
    expect(dialog()?.querySelector("input")?.value).toBe("alex")
    expect(dialog()?.textContent).toContain("Hand off")
  })

  it("[HANDOVER-020|test|leaving-while-the-key-is-read] can be left while the key is looked up, and then sends nothing", async () => {
    const { accountKey, around } = keyless({ hasRecoveryCode: true })
    let answer = () => {}
    const held = new Promise<void>((done) => (answer = done))
    const standing = accountKey.standing.bind(accountKey)
    accountKey.standing = async () => {
      await held
      return standing()
    }
    const page = await handedWindow(root, () => around(<HandoverDialogHost />))
    await open(page)
    await send("alex")
    expect(dialog()?.textContent).toContain("Waiting for your key…")
    const cancel = [...(dialog()?.querySelectorAll("button") ?? [])].find(
      (each) => each.textContent === "Cancel",
    )
    await act(async () => cancel?.click())
    expect(dialog()).toBe(null)
    await act(async () => answer())
    await act(() => settle())
    expect(page.start).not.toHaveBeenCalled()
  })
})
