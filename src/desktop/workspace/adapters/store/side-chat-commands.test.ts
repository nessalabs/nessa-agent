import { expect, it } from "vitest"
import { fakeSource, settle, testStore } from "../../testing"
import {
  chatSpokenOf,
  listedSessions,
  paneIds,
  sideChatOf,
} from "../../application/workspace-state"
import { shownSessionIds } from "../../application/usecases/updates"
import { emptyTranscript } from "../../model/transcript"
import {
  answerQuestion,
  approve,
  deleteSession,
  followWorkspace,
  loadWorkspace,
  newSession,
  openSession,
  openWidget,
  startSideChat,
  stopTurn,
} from "./commands"

async function ready() {
  const source = fakeSource()
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  store.dispatch(followWorkspace())
  await settle()
  const start = async (sessionId: string) => {
    const side = await store.dispatch(startSideChat({ sessionId, initiator: "person" }))
    await settle()
    return side
  }
  return { source, store, start, state: () => store.getState().workspace }
}

it("SIDECHAT-002: opens the chat, holds its side chat out of the list and reads it", async () => {
  const { source, start, state } = await ready()
  await expect(start("a")).resolves.toBe("a-side")
  expect(paneIds(state().panes)).toEqual(["a"])
  expect(sideChatOf(state(), "a")?.id).toBe("a-side")
  expect(listedSessions(state()).map(({ id }) => id)).not.toContain("a-side")
  expect(shownSessionIds(state())).toContain("a-side")
  expect(source.calls).toContainEqual(["transcript", "a-side"])
})

it("SIDECHAT-001: goes to the side chat that is open instead of starting another", async () => {
  const { source, start } = await ready()
  await start("a")
  await expect(start("a")).resolves.toBe("a-side")
  expect(source.calls.filter(([method]) => method === "startSideChat")).toHaveLength(1)
})

it("SIDECHAT-001: opening a side chat by its id opens the chat it is beside", async () => {
  const { store, start, state } = await ready()
  await start("a")
  store.dispatch(openSession({ sessionId: "b" }))
  store.dispatch(openSession({ sessionId: "a-side" }))
  expect(paneIds(state().panes)).toEqual(["a"])
})

it("SIDECHAT-001: is gone once closed, and its chat stays open", async () => {
  const { store, start, state } = await ready()
  await start("a")
  await store.dispatch(deleteSession({ sessionId: "a-side", initiator: "person" }))
  await settle()
  expect(sideChatOf(state(), "a")).toBeUndefined()
  expect(state().transcripts).not.toHaveProperty("a-side")
  expect(paneIds(state().panes)).toEqual(["a"])
})

it("SIDECHAT-001: approving, answering and stopping work in it while its chat is shown", async () => {
  const { source, store, start } = await ready()
  await start("a")
  source.emit({
    kind: "transcript",
    transcript: {
      ...emptyTranscript("a-side"),
      revision: 2,
      activity: { label: "Working", since: 1 },
      approvals: [
        {
          id: "run",
          command: "cargo test",
          reason: "Tests",
          origin: { kind: "agent" },
          ask: "tool",
          options: [{ id: "allow", label: "Allow", choice: "once" }],
        },
      ],
      questions: [
        { executionId: "turn", questionId: "q", message: "Where?", questions: [] },
      ],
    },
  })
  await settle()
  const act = async () => [
    await store.dispatch(
      approve({
        sessionId: "a-side",
        approvalId: "run",
        scope: "once",
        initiator: "person",
        optionId: "allow",
      }),
    ),
    (
      await store.dispatch(
        answerQuestion({
          sessionId: "a-side",
          executionId: "turn",
          questionId: "q",
          choices: [],
          initiator: "person",
        }),
      )
    ).status,
    await store.dispatch(stopTurn({ sessionId: "a-side", initiator: "person" })),
  ]
  expect(await act()).toEqual(["sent", "sent", "sent"])
  store.dispatch(openSession({ sessionId: "b" }))
  expect(
    await store.dispatch(stopTurn({ sessionId: "a-side", initiator: "person" })),
  ).toBe("not-asked")
})

it("SIDECHAT-001: a link to a message in it opens its chat and finds the message there", async () => {
  const { store, start, state } = await ready()
  await start("a")
  store.dispatch(openSession({ sessionId: "b" }))
  const turn = { turnId: "turn", reply: true }
  store.dispatch(openSession({ sessionId: "a-side", turn }))
  expect(paneIds(state().panes)).toEqual(["a"])
  expect(state().turnAsked).toEqual({ sessionId: "a-side", place: turn })
  expect(chatSpokenOf(state(), "b", "a-side")?.id).toBe("a-side")
})

it("SIDECHAT-001: what is opened from it opens in its chat's panel", async () => {
  const { store, start, state } = await ready()
  await start("a")
  const widget = { plugin: "experiments", id: "run" }
  store.dispatch(openWidget({ widget, place: "panel", origin: "a-side" }))
  expect(state().panels.a?.tabs).toEqual([widget])
  expect(state().panels).not.toHaveProperty("a-side")
})

it("a chat not begun starts no side chat", async () => {
  const { source, store, start } = await ready()
  const draft = store.dispatch(newSession())!
  await expect(start(draft)).resolves.toBeUndefined()
  source.refuse("startSideChat", "unavailable")
  await expect(start("a")).resolves.toBeUndefined()
})
