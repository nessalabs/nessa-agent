import assert from "node:assert/strict"
import type { BookmarkItem, BookmarkStep } from "@nessa/client/internal"
import type { Action, CheckContext, Invariant, RecordSnapshot } from "../../src/api.ts"
import type { Random } from "../../src/api.ts"
import { newChat, sendText } from "../../src/client-steps.ts"
import { gateway, mock, modelRun, waitFor } from "../../src/index.ts"
import {
  OWN_LISTS,
  afterStep,
  isInside,
  roomFor,
  ownLists,
  wanted,
  type OwnLists,
} from "../own-lists.ts"

const SECONDS = 15_000

const ids = () => ({ requestId: crypto.randomUUID() })
const windowOf = async ({ people }: CheckContext) => (await people.owner!.app()).window

const setAside: Action = {
  name: "set-aside",
  async run(context, random) {
    const client = await context.people.owner!.app()
    const mine = wanted(context)
    if (mine.chats.length < 4) {
      const { sessionId } = await newChat(client, { agent: "codex" })
      mine.chats.push(sessionId)
    }
    const ask = { sessionId: random.pick(mine.chats), untilMs: 1 + random.int(10 ** 12) }
    const request = ids()
    const first = await client.window.setReminder(ask, request)
    mine.reminders.set(ask.sessionId, ask.untilMs)
    mine.repeat = async () => {
      const again = await (
        await windowOf(context)
      )
        .setReminder(ask, request)
        .catch((error: { readonly code?: string }) => {
          if (mine.chats.includes(ask.sessionId)) throw error
          assert.equal(error.code, "reminder_session_not_found")
          return first
        })
      assert.deepEqual(again, first, "a repeated reminder is answered as before")
    }
  },
}

const bringBack: Action = {
  name: "bring-back",
  enabled: (context) => wanted(context).chats.length > 0,
  async run(context, random) {
    const mine = wanted(context)
    const sessionId = random.pick(mine.chats)
    await (await windowOf(context)).deleteReminder({ sessionId })
    mine.reminders.delete(sessionId)
  },
}

const writeInChat: Action = {
  name: "write-in-chat",
  enabled: (context) => wanted(context).chats.length > 0,
  async run(context, random) {
    const client = await context.people.owner!.app()
    const mine = wanted(context)
    const sessionId = random.pick(mine.chats)
    await sendText(client, sessionId, `carry on ${random.int(1_000_000)}`)
    mine.reminders.delete(sessionId)
    await waitFor(
      async () => (await client.window.listReminders({})).items,
      (items) => items.every((item) => item.sessionId !== sessionId),
      AbortSignal.any([context.abort, AbortSignal.timeout(SECONDS)]),
      "the message to clear its chat's reminder",
    )
  },
}

const deleteChat: Action = {
  name: "delete-chat",
  enabled: (context) => wanted(context).chats.length > 1,
  async run(context, random) {
    const client = await context.people.owner!.app()
    const mine = wanted(context)
    const [sessionId] = mine.chats.splice(random.int(mine.chats.length), 1)
    await client.sessions.delete({ sessionId: sessionId! })
    mine.reminders.delete(sessionId!)
  },
}

function place(items: readonly BookmarkItem[], random: Random, moving?: string) {
  const folders = items.filter(
    ({ itemId, url }) =>
      url === undefined &&
      !(moving && isInside(items, moving, itemId)) &&
      roomFor(items, itemId, moving),
  )
  const folderId =
    folders.length > 0 && random.next() < 0.6 ? random.pick(folders).itemId : undefined
  const beside = items.filter(
    (item) => item.folderId === folderId && item.itemId !== moving,
  )
  const beforeId =
    beside.length > 0 && random.next() < 0.5 ? random.pick(beside).itemId : undefined
  return {
    ...(folderId === undefined ? {} : { folderId }),
    ...(beforeId === undefined ? {} : { beforeId }),
  }
}

function nextStep(
  items: readonly BookmarkItem[],
  random: Random,
  made: number,
): BookmarkStep {
  const kind =
    items.length === 0
      ? "add"
      : random.pick(["add", "add", "move", "move", "rename", "delete"] as const)
  if (kind === "add") {
    const page = random.next() < 0.6 ? { url: `https://page-${made}.test/` } : {}
    return {
      kind,
      itemId: `item-${made}`,
      name: `Made ${made}`,
      ...page,
      ...place(items, random),
    }
  }
  const { itemId } = random.pick(items)
  if (kind === "rename") return { kind, itemId, name: `Renamed ${made}` }
  return kind === "move"
    ? { kind, itemId, ...place(items, random, itemId) }
    : { kind, itemId }
}

const fileBookmarks: Action = {
  name: "file-bookmarks",
  async run(context, random) {
    const mine = wanted(context)
    const { window } = await context.people.owner!.app()
    const { revision } = await window.listBookmarks({})
    const before = mine.bookmarks
    let after = before
    const steps: BookmarkStep[] = []
    for (let left = 1 + random.int(4); left > 0; left -= 1) {
      const step = nextStep(after, random, (mine.made += 1))
      steps.push(step)
      after = afterStep(after, step)
    }
    if (random.next() < 0.2) {
      const gone: BookmarkStep = { kind: "delete", itemId: "never-made" }
      await assert.rejects(window.changeBookmark({ steps: [...steps, gone] }), {
        code: "bookmark_not_found",
      })
      return
    }
    const ask = { steps, ifRevision: revision }
    const requests = [ids(), ids()]
    const answers = await Promise.allSettled(
      requests.map((request) => window.changeBookmark(ask, request)),
    )
    const won = answers.findIndex(({ status }) => status === "fulfilled")
    const first = answers[won]
    const late = answers[1 - won]
    assert.ok(first?.status === "fulfilled" && late, "one of two windows gets its change")
    mine.bookmarks = after
    const changed = JSON.stringify(after) !== JSON.stringify(before)
    assert.equal(first.value.revision > revision, changed, "a change moves the revision")
    if (changed)
      assert.equal(
        late.status === "rejected" ? late.reason.code : "done twice",
        "revision_moved",
      )
    mine.repeat = async () => {
      const again = await (await windowOf(context)).changeBookmark(ask, requests[won]!)
      assert.deepEqual(again, first.value, "a repeated change is answered as before")
    }
  },
}

const sendAgain: Action = {
  name: "send-again",
  enabled: (context) => wanted(context).repeat !== undefined,
  run: async (context) => wanted(context).repeat?.(),
}

const row = (snapshot: RecordSnapshot, which: string) =>
  snapshot[OWN_LISTS]?.find(({ key }) => key[0] === which)?.value as OwnLists

const withKept = (
  snapshot: RecordSnapshot,
  change: (kept: OwnLists) => Partial<OwnLists>,
): RecordSnapshot => ({
  ...snapshot,
  [OWN_LISTS]: (snapshot[OWN_LISTS] ?? []).map((each) => {
    if (each.key[0] !== "kept") return each
    const kept = each.value as OwnLists
    return { ...each, value: { ...kept, ...change(kept) } }
  }),
})

const words = (lists: OwnLists, which: keyof OwnLists) =>
  which === "reminders"
    ? lists.reminders.map((each) => each.join(" until ")).sort()
    : lists.bookmarks.map(
        ({ itemId, name, url = "a folder", folderId = "the top" }) =>
          `${itemId} "${name}" ${url} in ${folderId}`,
      )

const asAsked = (which: keyof OwnLists) => (snapshot: RecordSnapshot) => {
  const kept = words(row(snapshot, "kept"), which).join("\n")
  const asked = words(row(snapshot, "wanted"), which).join("\n")
  return kept === asked
    ? { holds: true as const }
    : { holds: false as const, why: `${which} kept:\n${kept}\nasked for:\n${asked}` }
}

const remindersAsAsked: Invariant = {
  name: "reminders-are-what-was-asked",
  rule: "REMINDERS-001",
  records: [OWN_LISTS],
  faults: ["restart"],
  control: {
    name: "a chat nobody set aside has a reminder",
    plant: (snapshot) =>
      withKept(snapshot, ({ reminders }) => ({
        reminders: [...reminders, ["a chat nobody set aside", 1]],
      })),
  },
  check: asAsked("reminders"),
}

const bookmarksAsAsked: Invariant = {
  name: "bookmarks-are-what-was-asked",
  rule: "BOOKMARKS-001",
  records: [OWN_LISTS],
  faults: ["restart"],
  control: {
    name: "a bookmark nobody added is kept",
    plant: (snapshot) =>
      withKept(snapshot, ({ bookmarks }) => ({
        bookmarks: [...bookmarks, { itemId: "stray", name: "Stray" }],
      })),
  },
  check: asAsked("bookmarks"),
}

export default modelRun({
  name: "own-lists-under-restarts",
  rules: ["REMINDERS-001", "BOOKMARKS-001"],
  needs: ["world.local", "agent.mock", "records.read"],
  world: {
    gateway: gateway.local(),
    agents: { codex: mock.codex() },
    records: [ownLists],
  },
  actions: [setAside, bringBack, writeInChat, deleteChat, fileBookmarks, sendAgain],
  invariants: [remindersAsAsked, bookmarksAsAsked],
  envelope: { faults: ["restart"] },
  steps: 50,
})
