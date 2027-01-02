// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { makeDesktopStore } from "../../../store"
import type { ChatPlaces, CloudPlaces } from "../../application/ports"
import { createQuestionFlights } from "../../application/question-flights"
import { workspaceActions } from "../../adapters/store/slice"
import { loadWorkspace } from "../../adapters/store/commands"
import {
  selectChatMoving,
  selectMovesAway,
  selectRunsInTheCloud,
} from "../../adapters/store/selectors"
import type { ChatPlace } from "../../model/chat-place"
import { desktopEventBus } from "../../../adapters/desktop-event-bus"
import {
  fakeSource,
  keptFilter,
  roomyGrid,
  settle,
  testIndex,
  silentChatActs,
} from "../../testing"
import { ChatPlaceRow } from "./chat-place"
import { CloudSign } from "./cloud-sign"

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

async function shown({
  canMove = true,
  connect = () => new Promise(() => {}),
  box = async () => ({ gatewayId: "gw-box", boxId: "box-1" }),
  reach = async () => {},
}: { canMove?: boolean } & Partial<Pick<CloudPlaces, "connect" | "box" | "reach">> = {}) {
  const index = testIndex()
  const sessionId = index.sessions[0]?.id
  if (!sessionId) throw new Error("no chat in the test index")
  const move = vi.fn<ChatPlaces["move"]>(async () => null)
  const cloudPlaces: CloudPlaces = {
    chosen: async () => "boat",
    connect,
    box,
    reach,
    identity: async () => "mac-identity",
  }
  let next = 0
  const store = makeDesktopStore({
    workspace: fakeSource(index),
    now: () => 1000,
    newId: () => `id-${++next}`,
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    chatActs: silentChatActs,
    cloudPlaces,
    ...(canMove
      ? {
          chatPlaces: {
            current: () => [],
            read: async () => [],
            subscribe: () => () => {},
            move,
          },
        }
      : {}),
  })
  await store.dispatch(loadWorkspace())
  await act(async () =>
    root.render(
      <Provider store={store}>
        <CloudSign sessionId={sessionId} />
        <ChatPlaceRow sessionId={sessionId} folder="/code/nessa" />
      </Provider>,
    ),
  )
  const hear = (place: Partial<ChatPlace>) =>
    act(async () => {
      store.dispatch(
        workspaceActions.chatPlacesHeard({
          places: [
            {
              sessionId,
              work: "here",
              boxId: null,
              trouble: null,
              told: null,
              ...place,
            },
          ],
        }),
      )
    })
  return { store, sessionId, move, hear }
}

const find = (selector: string) => host.querySelector<HTMLElement>(selector)
const press = async (selector: string) => {
  const target = find(selector)
  if (!target) throw new Error(`no ${selector}`)
  await act(async () => target.click())
  await act(() => settle())
}
const place = () => {
  const row = find("[data-chat-place]")
  if (!row) throw new Error("no place row")
  return row
}

describe("CHATMOVE-013: Environment says where a chat runs and moves it", () => {
  it("never names the copy's folder as this computer's", async () => {
    const { hear } = await shown()
    await press("[data-chat-place-open]")
    const here = () => find('[data-chat-place-choice="here"]')?.textContent
    expect(here()).toContain("/code/nessa")
    for (const work of ["there", "returning"] as const) {
      await hear({ work, boxId: "box-1" })
      expect(here()).not.toContain("/code/nessa")
    }
  })

  it("keeps the cloud's name while the chat goes, when it is there and when it returns", async () => {
    const { store, hear } = await shown()
    await act(async () => {
      store.dispatch(
        workspaceActions.gatewaysUpdated({
          gateways: [
            {
              gatewayId: "gw-box",
              label: "My box",
              url: "wss://box.example.com/",
              isLocal: false,
              status: "connected",
              cloudBox: { boxId: "box-1", cloud: "boat" },
              updatedAtMs: 0,
            },
          ],
        }),
      )
    })
    await press("[data-chat-place-open]")
    for (const work of ["going", "there", "returning"] as const) {
      await hear({ work, boxId: "box-1" })
      expect(find('[data-chat-place-choice="cloud"]')?.textContent).toContain("Boat")
    }
  })

  it("opens the list of boxes only after a failure that may have left one", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {})
    const refused = { refusal: "box_no_release", changedNothing: true }
    await shown({
      connect: async () => "connected",
      box: () => Promise.reject(refused),
    })
    const opened = vi.fn()
    const stop = desktopEventBus.on("open-settings", opened)
    const button = (label: string) =>
      [...host.querySelectorAll("button")].find((each) => each.textContent === label)
    await press("[data-chat-place-open]")
    await press('[data-chat-place-choice="cloud"]')
    expect(find("[data-chat-place-note]")?.textContent).toContain("No machine was made")
    expect(button("See boxes")).toBeUndefined()

    Object.assign(refused, { refusal: "box_bootstrap_failed", changedNothing: false })
    await act(async () => button("Try again")?.click())
    await act(() => settle())
    expect(find("[data-chat-place-note]")?.textContent).toContain("costs money")
    await act(async () => button("See boxes")?.click())
    expect(opened).toHaveBeenCalledExactlyOnceWith(
      expect.objectContaining({ tab: "devices" }),
    )
    stop()
  })

  it("opens the list of boxes when a box was made and doesn't answer", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {})
    await shown({
      connect: async () => "connected",
      reach: () => Promise.reject(new Error("The cloud box did not answer")),
    })
    await press("[data-chat-place-open]")
    await press('[data-chat-place-choice="cloud"]')
    expect(find("[data-chat-place-note]")?.textContent).toContain("didn’t answer")
    expect(find("[data-chat-place-note]")?.textContent).toContain("See boxes")
  })

  it("opens the list of boxes when the box is ready and the chat has to stay", async () => {
    const { move } = await shown({ connect: async () => "connected" })
    move.mockResolvedValue("This chat’s folder is too large to move.")
    await press("[data-chat-place-open]")
    await press('[data-chat-place-choice="cloud"]')
    expect(find("[data-chat-place-note]")?.textContent).toContain("too large to move")
    expect(find("[data-chat-place-note]")?.textContent).toContain("See boxes")
  })

  it("offers this computer and the cloud, with the one it runs on marked", async () => {
    await shown()
    expect(find("[data-chat-place-choice]")).toBeNull()
    await press("[data-chat-place-open]")
    expect(find('[data-chat-place-choice="here"]')?.getAttribute("aria-pressed")).toBe(
      "true",
    )
    expect(find('[data-chat-place-choice="cloud"]')?.getAttribute("aria-pressed")).toBe(
      "false",
    )
    expect(find("[data-cloud-sign]")).toBeNull()
  })

  it("shows the step while it gets the cloud ready, and can be called off", async () => {
    await shown()
    await press("[data-chat-place-open]")
    await press('[data-chat-place-choice="cloud"]')
    expect(place().dataset).toMatchObject({
      chatPlace: "cloud",
      chatPlaceDoing: "Waiting for sign-in…",
    })
    await press("[data-chat-place-open]")
    await press('[data-chat-place-choice="here"]')
    expect(place().dataset.chatPlace).toBe("here")
    expect(place().dataset.chatPlaceDoing).toBeUndefined()
  })

  it.each([
    ["going", "cloud", "Moving there…", false],
    ["there", "cloud", undefined, true],
    ["returning", "here", "Coming back…", true],
  ] as const)("a chat that is %s", async (work, heads, doing, sign) => {
    const { hear, store, sessionId } = await shown()
    await hear({ work, boxId: "box-1" })
    expect(place().dataset.chatPlace).toBe(heads)
    expect(place().dataset.chatPlaceDoing).toBe(doing)
    expect(find("[data-cloud-sign]") !== null).toBe(sign)
    if (sign) expect(find("[data-cloud-sign]")?.getAttribute("aria-hidden")).toBe("false")
    expect(find('.sr-only[role="status"]')?.textContent).toBe(doing ?? "Runs on Cloud")
    expect(selectRunsInTheCloud(store.getState(), sessionId)).toBe(sign)
    expect(selectChatMoving(store.getState(), sessionId)).toBe(work !== "there")
  })

  it("can't be sent away while it is still coming back", async () => {
    const { hear } = await shown()
    await hear({ work: "returning", boxId: "box-1" })
    await press("[data-chat-place-open]")
    const cloud = find('[data-chat-place-choice="cloud"]')
    expect(cloud?.matches(":disabled")).toBe(true)
  })

  it("stops saying that a move failed once the chat is where it was wanted", async () => {
    const { hear, store, sessionId } = await shown()
    const failed = { phase: "failed", v: 1, target: "cloud", cause: "lost" } as const
    await act(async () => {
      store.dispatch(workspaceActions.chatMoveChanged({ sessionId, move: failed }))
    })
    expect(find("[data-chat-place-note] button")).not.toBeNull()
    await hear({ work: "there", boxId: "box-1" })
    expect(find("[data-chat-place-note]")?.textContent).toBe("")
  })

  it("says what holds a move up in the server's words", async () => {
    const { hear } = await shown()
    await hear({ work: "going", boxId: "box-1", trouble: "The cloud machine is asleep." })
    expect(find("[data-chat-place-note]")?.textContent).toBe(
      "The cloud machine is asleep.",
    )
  })

  it("is offered only where chats can move, and never for someone else's chat", async () => {
    const { store, sessionId } = await shown()
    expect(selectMovesAway(store.getState(), sessionId)).toBe(true)
    expect(selectMovesAway(store.getState(), "unknown")).toBe(false)
    await act(async () => root.unmount())
    root = createRoot(host)
    const without = await shown({ canMove: false })
    expect(selectMovesAway(without.store.getState(), sessionId)).toBe(false)
  })
})
