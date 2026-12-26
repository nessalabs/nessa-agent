import { describe, expect, it, vi } from "vitest"
import { makeDesktopStore } from "../../../store"
import {
  WorkspaceSourceError,
  type ChatPlaces,
  type CloudPlaces,
  type WorkspaceSource,
} from "../../application/ports"
import { createQuestionFlights } from "../../application/question-flights"
import type { ChatPlace } from "../../model/chat-place"
import { qualifyEntityId } from "../../model/gateway-id"
import { emptyTranscript } from "../../model/transcript"
import { fakeSource, keptFilter, opus, roomyGrid, settle, testIndex } from "../../testing"
import { chatHeadsFor, chatMoveOf, moveChat, retryChatMove } from "./chat-move-commands"
import {
  changeModel,
  chooseAccess,
  loadWorkspace,
  resendMessage,
  sendMessage,
  sendWaits,
} from "./commands"
import { retryModelRefresh } from "./model-commands"
import { workspaceActions } from "./slice"

const BOX = "0b9d2f3e-1c4a-4f6b-8a7d-2e5c9f1b3a40"

async function setUp(
  options: {
    connect?: CloudPlaces["connect"]
    stays?: () => string | null
    move?: ChatPlaces["move"]
    send?: WorkspaceSource["send"]
    places?: (put: (next: readonly ChatPlace[]) => void) => void
  } = {},
) {
  const asked: string[] = []
  const index = testIndex()
  const sessionId = index.sessions[0]!.id
  let places: readonly ChatPlace[] = []
  const cloudPlaces: CloudPlaces = {
    chosen: async () => "boat",
    connect: options.connect ?? (async () => "connected"),
    box: async () => {
      asked.push("box")
      return { gatewayId: "gw-box", boxId: BOX }
    },
    reach: async () => {
      asked.push("reach")
    },
    identity: async () => "mac-identity",
  }
  const chatPlaces: ChatPlaces = {
    current: () => places,
    read: async () => places,
    subscribe: () => () => {},
    move:
      options.move ??
      (async (id, boxId) => {
        asked.push(`move ${id} ${boxId}`)
        const stays = options.stays?.() ?? null
        if (stays === null)
          places = [
            {
              sessionId: id,
              work: boxId === null ? "here" : "going",
              boxId,
              trouble: null,
              told: null,
            },
          ]
        return stays
      }),
  }
  let next = 0
  const source = fakeSource(index)
  if (options.send) source.send = options.send
  const read = source.index.bind(source)
  options.places?.((next) => (places = next))
  source.index = async () => ({ ...(await read()), chatPlaces: places })
  const store = makeDesktopStore({
    workspace: source,
    now: () => 1000,
    newId: () => `id-${++next}`,
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    cloudPlaces,
    chatPlaces,
  })
  await store.dispatch(loadWorkspace())
  await settle()
  const now = () => chatMoveOf(store.getState().workspace, sessionId)
  const heads = () => chatHeadsFor(store.getState().workspace, sessionId)
  return { store, sessionId, asked, now, heads, source }
}

describe("CHATMOVE-013: moving one chat from the window", () => {
  it("signs in, finds the box, reaches it and moves the chat, with no copy of the project", async () => {
    const { store, sessionId, asked, now, heads } = await setUp()
    store.dispatch(moveChat({ sessionId, to: "cloud" }))
    expect(now()).toMatchObject({ phase: "moving", step: "signIn" })
    await vi.waitFor(() => expect(now().phase).toBe("settled"))
    expect(asked).toEqual(["box", "box", "reach", "box", `move ${sessionId} ${BOX}`])
    expect(heads()).toBe("cloud")
  })

  it("comes home without asking the cloud anything", async () => {
    const { store, sessionId, asked, now, heads } = await setUp()
    store.dispatch(moveChat({ sessionId, to: "cloud" }))
    await vi.waitFor(() => expect(heads()).toBe("cloud"))
    await vi.waitFor(() => expect(now().phase).toBe("settled"))
    asked.length = 0
    store.dispatch(moveChat({ sessionId, to: "here" }))
    await vi.waitFor(() => expect(heads()).toBe("here"))
    expect(asked).toEqual([`move ${sessionId} null`])
  })

  it("picking this computer again before the chat left calls the move off", async () => {
    let connected = (_: "connected") => {}
    const { store, sessionId, asked, now } = await setUp({
      connect: () => new Promise((resolve) => (connected = resolve)),
    })
    store.dispatch(moveChat({ sessionId, to: "cloud" }))
    await settle()
    store.dispatch(moveChat({ sessionId, to: "here" }))
    connected("connected")
    await settle()
    expect(now().phase).toBe("settled")
    expect(asked).toEqual([])
  })

  it("shows the server's own words when the chat has to stay, and tries again", async () => {
    let stays: string | null = "This chat is still working."
    const { store, sessionId, now, heads } = await setUp({ stays: () => stays })
    store.dispatch(moveChat({ sessionId, to: "cloud" }))
    await vi.waitFor(() =>
      expect(now()).toMatchObject({
        phase: "failed",
        cause: "refused",
        said: "This chat is still working.",
      }),
    )
    expect(heads()).toBe("here")
    stays = null
    store.dispatch(retryChatMove(sessionId))
    await vi.waitFor(() => expect(heads()).toBe("cloud"))
  })

  it("tells what became of a message whose chat was listed anew meanwhile", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {})
    let fail = (_: Error) => {}
    const { store, sessionId } = await setUp({
      send: () => new Promise((_, reject) => (fail = reject)),
    })
    const there = qualifyEntityId("gw-box", sessionId)
    const sent = store.dispatch(
      sendMessage({ sessionId, text: "hello", initiator: "person" }),
    )
    await settle()
    const placed = (work: ChatPlace["work"], shown: string) =>
      store.dispatch(
        workspaceActions.chatPlacesHeard({
          places: [{ sessionId, work, boxId: BOX, trouble: null, told: null }],
          listedAs: { [sessionId]: shown },
        }),
      )
    placed("there", there)
    fail(new Error("gone"))
    await sent
    const row = () => store.getState().workspace.outbox[there]?.[0]
    expect(row()?.delivery?.state).toBe("failed")
    placed("returning", there)
    const again = { sessionId: there, messageId: row()?.id ?? "", initiator: "person" }
    expect(await store.dispatch(resendMessage({ ...again, initiator: "person" }))).toBe(
      "not-asked",
    )
    error.mockRestore()
  })

  it.each(["taken", "refused"] as const)(
    "a model asked for as the chat is listed anew is %s, and the message goes on",
    async (answer) => {
      const error = vi.spyOn(console, "error").mockImplementation(() => {})
      const sent = vi.fn(async () => {})
      const { store, sessionId, source } = await setUp({ send: sent })
      const there = qualifyEntityId("gw-box", sessionId)
      let settleModel = () => {}
      source.setModel = (_, model, { requestId }) =>
        new Promise((resolve, reject) => {
          settleModel = () =>
            answer === "taken"
              ? resolve({
                  requestId,
                  model: model.modelId,
                  approvalMode: "ask",
                  effect: "nextTurn",
                })
              : reject(new WorkspaceSourceError("unavailable"))
        })
      const model = { provider: opus.provider, modelId: "claude-sonnet-5" }
      store.dispatch(changeModel({ sessionId, model }))
      const send = store.dispatch(
        sendMessage({ sessionId, text: "hello", initiator: "person" }),
      )
      await settle()
      expect(store.getState().workspace.modelChoices[sessionId]?.state).toBe("asking")
      store.dispatch(
        workspaceActions.chatPlacesHeard({
          places: [{ sessionId, work: "there", boxId: BOX, trouble: null, told: null }],
          listedAs: { [sessionId]: there },
        }),
      )
      source.transcript = async (id) => ({
        ...emptyTranscript(id),
        revision: 9,
        agent: "claude",
        model,
      })
      settleModel()
      await send
      await settle()
      const { modelChoices, outbox } = store.getState().workspace
      expect(modelChoices[sessionId]).toBeUndefined()
      expect(modelChoices[there]?.state).not.toBe("asking")
      expect(outbox[there]?.[0]?.delivery?.state).not.toBe("sending")
      expect(sent).toHaveBeenCalledTimes(answer === "taken" ? 1 : 0)
      error.mockRestore()
    },
  )

  it("reads a chat's words where it is now when it moves during the read", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {})
    const { store, sessionId, source } = await setUp()
    const there = qualifyEntityId("gw-box", sessionId)
    const model = { provider: opus.provider, modelId: "claude-sonnet-5" }
    source.setModel = async (_, { modelId }, { requestId }) => ({
      requestId,
      model: modelId,
      approvalMode: "ask",
      effect: "nextTurn",
    })
    source.transcript = () => Promise.reject(new WorkspaceSourceError("unavailable"))
    store.dispatch(changeModel({ sessionId, model }))
    void store.dispatch(sendMessage({ sessionId, text: "hello", initiator: "person" }))
    await settle()
    expect(store.getState().workspace.modelChoices[sessionId]?.state).toBe(
      "refresh-required",
    )
    const asked: string[] = []
    let answer = () => {}
    source.transcript = (id) => {
      asked.push(id)
      const words = { ...emptyTranscript(id), revision: 9, agent: "claude", model }
      if (id === there) return Promise.resolve(words)
      return new Promise((resolve) => (answer = () => resolve(words)))
    }
    const retried = store.dispatch(retryModelRefresh(sessionId))
    await settle()
    store.dispatch(
      workspaceActions.chatPlacesHeard({
        places: [{ sessionId, work: "there", boxId: BOX, trouble: null, told: null }],
        listedAs: { [sessionId]: there },
      }),
    )
    answer()
    expect(await retried).toBe(true)
    expect(asked.filter((id) => id === there)).not.toEqual([])
    expect(store.getState().workspace.modelChoices[there]).toBeUndefined()
    error.mockRestore()
  })

  it("a message sent again as the chat is listed anew goes out where the chat is now", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {})
    const sent: string[] = []
    let refused = false
    const { store, sessionId, source } = await setUp({
      send: async (message) => {
        sent.push(message.sessionId)
        if (refused) return
        refused = true
        throw new WorkspaceSourceError("not-supported", undefined, {
          code: "selection_changed",
          message: "changed",
        })
      },
    })
    const there = qualifyEntityId("gw-box", sessionId)
    await store.dispatch(sendMessage({ sessionId, text: "hello", initiator: "person" }))
    const failed = store.getState().workspace.outbox[sessionId]?.[0]
    expect(failed?.delivery?.state).toBe("failed")
    let answer = () => {}
    source.transcript = (id) => {
      const words = { ...emptyTranscript(id), revision: 9, agent: "claude", model: opus }
      if (id === there) return Promise.resolve(words)
      return new Promise((resolve) => (answer = () => resolve(words)))
    }
    const again = store.dispatch(
      resendMessage({ sessionId, messageId: failed?.id ?? "", initiator: "person" }),
    )
    await settle()
    store.dispatch(
      workspaceActions.chatPlacesHeard({
        places: [{ sessionId, work: "there", boxId: BOX, trouble: null, told: null }],
        listedAs: { [sessionId]: there },
      }),
    )
    answer()
    expect(await again).toBe("sent")
    expect(sent).toEqual([sessionId, there])
    error.mockRestore()
  })

  it("an access change asked for as the chat is listed anew settles under its new id", async () => {
    const { store, sessionId, source } = await setUp()
    const there = qualifyEntityId("gw-box", sessionId)
    let refuse = () => {}
    source.setAccess = () =>
      new Promise((_, reject) => {
        refuse = () => reject(new WorkspaceSourceError("unavailable"))
      })
    const chosen = store.dispatch(
      chooseAccess({ sessionId, mode: "full", initiator: "person" }),
    )
    await settle()
    expect(store.getState().workspace.accessChoices[sessionId]?.state).toBe("changing")
    store.dispatch(
      workspaceActions.chatPlacesHeard({
        places: [{ sessionId, work: "there", boxId: BOX, trouble: null, told: null }],
        listedAs: { [sessionId]: there },
      }),
    )
    refuse()
    expect(await chosen).toBe("refused")
    const { accessChoices } = store.getState().workspace
    expect(accessChoices[sessionId]).toBeUndefined()
    expect(accessChoices[there]?.state).not.toBe("changing")
  })

  it("a lost answer is no failure when the chat did move", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {})
    let put = (_: readonly ChatPlace[]) => {}
    const { store, sessionId, now, heads } = await setUp({
      places: (set) => (put = set),
      move: async (id, boxId) => {
        const told = { trouble: null, told: null }
        put([{ sessionId: id, work: "going", boxId, ...told }])
        throw new Error("gone")
      },
    })
    store.dispatch(moveChat({ sessionId, to: "cloud" }))
    await vi.waitFor(() => expect(heads()).toBe("cloud"))
    await vi.waitFor(() => expect(now().phase).toBe("settled"))
    expect(sendWaits(store.getState().workspace, sessionId)).toBe(true)
    error.mockRestore()
  })

  it("a lost answer fails the move instead of guessing", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {})
    const { store, sessionId, now } = await setUp({
      move: async () => {
        throw new Error("gone")
      },
    })
    store.dispatch(moveChat({ sessionId, to: "cloud" }))
    await vi.waitFor(() =>
      expect(now()).toMatchObject({ phase: "failed", cause: "lost" }),
    )
    error.mockRestore()
  })

  it("keeps the way back asked for when it is not known whether the chat left", async () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {})
    const asked: (string | null)[] = []
    let lose = () => {}
    const { store, sessionId, now } = await setUp({
      move: (_, boxId) => {
        asked.push(boxId)
        return boxId === null
          ? Promise.resolve(null)
          : new Promise((_, reject) => (lose = () => reject(new Error("gone"))))
      },
    })
    store.dispatch(moveChat({ sessionId, to: "cloud" }))
    await vi.waitFor(() => expect(now().phase).toBe("committing"))
    await vi.waitFor(() => expect(asked).toEqual([BOX]))
    expect(sendWaits(store.getState().workspace, sessionId)).toBe(true)
    store.dispatch(moveChat({ sessionId, to: "here" }))
    lose()
    await vi.waitFor(() => expect(asked).toEqual([BOX, null]))
    await vi.waitFor(() => expect(now().phase).toBe("settled"))
    expect(sendWaits(store.getState().workspace, sessionId)).toBe(false)
    error.mockRestore()
  })
})
