import { expect, it } from "vitest"
import { fakeSource, settle, testStore } from "../../testing"
import { listedSessions, paneIds, sideChatOf } from "../../application/workspace-state"
import { shownSessionIds } from "../../application/usecases/updates"
import {
  deleteSession,
  followWorkspace,
  loadWorkspace,
  newSession,
  openSession,
  startSideChat,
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

it("a chat not begun starts no side chat", async () => {
  const { source, store, start } = await ready()
  const draft = store.dispatch(newSession())!
  await expect(start(draft)).resolves.toBeUndefined()
  source.refuse("startSideChat", "unavailable")
  await expect(start("a")).resolves.toBeUndefined()
})
