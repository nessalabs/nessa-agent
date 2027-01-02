import { expect, it, vi } from "vitest"
import { storeConversations } from "../../../voice/adapters/store-chats"
import type { WorkspaceFailureReason } from "../../model/failure"
import { emptyTranscript } from "../../model/transcript"
import { fakeSource, keptFilter, roomyGrid, settle, testStore } from "../../testing"
import {
  archiveSession,
  deleteSession,
  followWorkspace,
  forkSession,
  loadWorkspace,
  openSession,
  pinSession,
  renameSession,
  startSideChat,
  stopTurn,
} from "./commands"

const who = { sessionId: "a", initiator: "person" } as const
const cases = [
  ["stop", "stop", () => stopTurn(who)],
  ["pin", "setPinned", () => pinSession({ ...who, pinned: true })],
  ["archive", "archive", () => archiveSession(who)],
  ["rename", "rename", () => renameSession({ ...who, title: "Better" })],
  ["fork", "fork", () => forkSession(who)],
  ["side-chat", "startSideChat", () => startSideChat(who)],
  ["delete", "delete", () => deleteSession(who)],
] as const

async function ready(isWorking = true) {
  vi.spyOn(console, "warn").mockImplementation(() => {})
  const source = fakeSource()
  source.transcripts.set("a", {
    ...emptyTranscript("a"),
    revision: 2,
    ...(isWorking ? { activity: { label: "Editing files", since: 0 } } : {}),
  })
  const chatActs = { failed: vi.fn(), asked: vi.fn() }
  const store = testStore(
    source,
    () => roomyGrid,
    keptFilter(),
    undefined,
    undefined,
    chatActs,
  )
  store.dispatch(followWorkspace())
  await store.dispatch(loadWorkspace())
  store.dispatch(openSession({ sessionId: "a" }))
  await settle()
  return { source, store, chatActs }
}

it.each(cases)(
  "[TOAST-007|test|every-action-says-so] %s says it was refused, that no answer came, and nothing when it went",
  async (act, method, command) => {
    for (const [reason, uncertain, outcome] of [
      ["not-ready", undefined, "refused"],
      ["unavailable", undefined, "unknown"],
      ["unavailable", false, "refused"],
      ["agent-unavailable", true, "unknown"],
    ] as const) {
      const { source, store, chatActs } = await ready()
      source.refuse(method, reason, undefined, uncertain)
      await store.dispatch<unknown>(command())
      expect(chatActs.failed.mock.calls).toEqual([
        [{ act, sessionId: "a", title: "Session a", outcome, reason }],
      ])
      expect(chatActs.asked.mock.calls).toEqual([[act, "a"]])
    }
    const { store, chatActs } = await ready()
    await store.dispatch<unknown>(command())
    expect(chatActs.failed).not.toHaveBeenCalled()
    expect(chatActs.asked.mock.calls).toEqual([[act, "a"]])
  },
)

it("[TOAST-007|test|two-at-once] an older fork that goes through leaves what a newer one said", async () => {
  const { source, store, chatActs } = await ready()
  const shown = new Set<string>()
  chatActs.asked.mockImplementation((act: string) => void shown.delete(act))
  chatActs.failed.mockImplementation(({ act }) => void shown.add(act))
  source.hold("fork")
  const older = store.dispatch(forkSession(who))
  source.refuse("fork", "not-ready")
  const newer = store.dispatch(forkSession(who))
  await source.release("fork")
  await Promise.all([older, newer])
  expect(shown).toEqual(new Set(["fork"]))
})

it("[TOAST-007|test|said-once] what an agent asked for, and what its own place says, and a chat that is gone raise nothing", async () => {
  const { source, store, chatActs } = await ready()
  source.refuse("archive", "not-ready")
  await store.dispatch(archiveSession({ sessionId: "a", initiator: "agent" }))
  source.refuse("delete", "not-ready")
  await store.dispatch(deleteSession({ ...who, saidBy: "caller" }))
  source.hold("delete")
  source.refuse("delete", "unavailable")
  const deleting = store.dispatch(deleteSession(who))
  source.eraseChat("a")
  await source.release("delete")
  expect(await deleting).toBe("unknown")
  expect(chatActs.failed).not.toHaveBeenCalled()
})

it.each<[string, WorkspaceFailureReason | undefined, boolean, string, number]>([
  ["stopped", undefined, true, "stopped", 0],
  ["nothing-to-stop", undefined, false, "nothing_running", 0],
  ["ended-meanwhile", "not-waiting", true, "nothing_running", 0],
  ["could-not-stop", "not-supported", true, "could_not_stop", 1],
  ["no-answer", "unavailable", true, "unknown", 1],
])(
  "[VOICECALL-007|test|%s] the voice is told how the stop ended",
  async (_, reason, isWorking, told, notes) => {
    const { source, store, chatActs } = await ready(isWorking)
    if (reason) source.refuse("stop", reason)
    expect(await storeConversations(store)("a").stop()).toBe(told)
    expect(chatActs.failed).toHaveBeenCalledTimes(notes)
  },
)
