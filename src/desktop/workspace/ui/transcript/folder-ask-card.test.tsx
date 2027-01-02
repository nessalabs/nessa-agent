// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { makeDesktopStore } from "../../../store"
import { loadWorkspace } from "../../adapters/store/commands"
import { workspaceActions } from "../../adapters/store/slice"
import { createQuestionFlights } from "../../application/question-flights"
import { LinkedFolderError, type LinkedFolders } from "../../application/ports"
import type { ChatPlace, FolderAsk } from "../../model/chat-place"
import { fakeSource, keptFilter, roomyGrid, settle, silentChatActs } from "../../testing"
import { FolderAskCard } from "./folder-ask-card"

const ask: FolderAsk = {
  askId: "a1",
  path: "/Users/sam/Movies/Sidebar recordings",
  why: "to see the flicker",
}
const placed = (folderAsk: FolderAsk | null): readonly ChatPlace[] => [
  { sessionId: "b", work: "there", boxId: "box", trouble: null, told: null, folderAsk },
]

let host: HTMLDivElement
let root: Root
beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  vi.restoreAllMocks()
})

async function shown(answer: LinkedFolders["answer"]) {
  let places = placed(ask)
  const store = makeDesktopStore({
    workspace: fakeSource(),
    now: () => 1000,
    newId: () => "id",
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    chatActs: silentChatActs,
    linkedFolders: {
      list: async () => [],
      link: async () => {},
      unlink: async () => {},
      answer,
    },
    chatPlaces: {
      current: () => places,
      read: async () => {
        store.dispatch(workspaceActions.chatPlacesHeard({ places }))
        return places
      },
      subscribe: () => () => {},
      move: async () => null,
    },
  })
  await store.dispatch(loadWorkspace())
  store.dispatch(workspaceActions.chatPlacesHeard({ places }))
  await act(async () =>
    root.render(
      <Provider store={store}>
        <FolderAskCard sessionId="b" />
      </Provider>,
    ),
  )
  await act(() => vi.waitFor(() => expect(card()).not.toBeNull()))
  return {
    asks: async (next: FolderAsk | null) => {
      places = placed(next)
      await act(async () => {
        store.dispatch(workspaceActions.chatPlacesHeard({ places }))
      })
      await act(settle)
    },
    settled: () => {
      places = placed(null)
    },
  }
}
const card = () => host.querySelector("[data-folder-ask]")
const press = async (label: string) => {
  const button = [...host.querySelectorAll("button")].find(
    (each) => each.textContent === label,
  )
  if (!button) throw new Error(`no ${label}`)
  await act(async () => button.click())
  await act(settle)
}

describe("FOLDERLINK-004: the question in the chat", () => {
  it("names the folder, where it is, what for and who may then use it", async () => {
    await shown(async () => {})
    expect(card()?.textContent).toContain("Use Sidebar recordings on This Mac?")
    expect(card()?.textContent).toContain(ask.path)
    expect(card()?.textContent).toContain("What for: to see the flicker")
    expect(card()?.textContent).toMatch(/Every chat in .+ can then read and change/)
  })

  it.each([
    ["Allow", true],
    ["Don’t allow", false],
  ] as const)("%s answers it once, and the card leaves", async (label, allow) => {
    const answer = vi.fn(async () => {})
    const { settled } = await shown(answer)
    settled()
    await press(label)
    expect(answer.mock.calls).toEqual([["a1", allow]])
    expect(card()).toBeNull()
  })

  it("says when the answer didn't go through, and takes another", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {})
    const answer = vi
      .fn<LinkedFolders["answer"]>()
      .mockRejectedValueOnce(new LinkedFolderError("unavailable"))
      .mockResolvedValue(undefined)
    const { settled } = await shown(answer)
    await press("Allow")
    expect(card()?.querySelector("[role=status]")?.textContent).toBe(
      "That didn’t go through. Try again.",
    )
    settled()
    await press("Allow")
    expect(answer).toHaveBeenCalledTimes(2)
    expect(card()).toBeNull()
  })

  it("takes no second answer from someone who may not give one, and says who can", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {})
    await shown(() => Promise.reject(new LinkedFolderError("not-allowed")))
    await press("Allow")
    expect(card()?.querySelector("[role=status]")?.textContent).toBe(
      "Only someone who can change this project can answer.",
    )
    expect(card()?.querySelectorAll("button:enabled")).toHaveLength(0)
  })

  it("leaves a newer question open to answer when an older answer comes late", async () => {
    let refuse = (_error: Error) => {}
    const { asks } = await shown(
      () =>
        new Promise((_resolve, reject) => {
          refuse = reject
        }),
    )
    await press("Allow")
    await asks({ ...ask, askId: "a2" })
    await act(async () => refuse(new LinkedFolderError("gone")))
    await act(settle)
    expect(card()?.getAttribute("data-folder-ask")).toBe("a2")
    expect(card()?.querySelector("[role=status]")).toBeNull()
    expect(card()?.querySelectorAll("button:enabled")).toHaveLength(2)
  })

  it("leaves when the chat comes home", async () => {
    const { asks } = await shown(async () => {})
    await asks(null)
    expect(card()).toBeNull()
  })
})
