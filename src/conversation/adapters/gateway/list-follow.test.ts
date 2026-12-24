import {
  following,
  Refusal,
  type ConversationListFollowed,
  type FollowOptions,
} from "@nessa/client/internal"
import { expect, it, vi } from "vitest"
import {
  FakeFollowGateway,
  FakeFollowTiming,
} from "../../../../packages/nessa-client/src/ports/follow-link-fake"
import { FOLLOW_RETRY_MS, gatewayEffects, type ChatConnection } from "./effects"

type Link = FakeFollowGateway<ConversationListFollowed, Refusal>

const flush = async () => {
  for (let turn = 0; turn < 15; turn++) await Promise.resolve()
}
const refusal = (code: string) =>
  new Refusal("conversation.followList", code, "no", { message: code, listed: true })
const row = (conversationId: string, updatedAtMs = 1) => ({
  conversationId,
  title: conversationId,
  preview: "",
  createdAtMs: 0,
  updatedAtMs,
  archived: false,
})
const listed = (...ids: string[]) => ({
  complete: true,
  conversations: ids.map((id) => ({
    ...row(id, id === "a" ? 1 : 2),
    running: false,
  })),
})

function panel(wait: () => Promise<void> = async () => {}) {
  const links: { archived: boolean; link: Link }[] = []
  const timing = new FakeFollowTiming()
  const client = {
    conversationList: {
      follow({ archived = false } = {}, options?: FollowOptions) {
        const link: Link = new FakeFollowGateway()
        links.push({ archived, link })
        return following(link, timing, options)
      },
    },
  } as unknown as ChatConnection
  const waited = vi.fn(wait)
  const effects = gatewayEffects(
    () => client,
    waited,
    () => 0,
  )
  const follow = (archived: boolean) => {
    const follower = { list: vi.fn(), failed: vi.fn() }
    return { ...follower, stop: effects.followList(archived, follower) }
  }
  return { links, timing, waited, follow }
}

it("PL8: active and archived are two follows, and one the gateway ends for now comes back by itself", async () => {
  const { links, timing, waited, follow } = panel()
  const active = follow(false)
  const archived = follow(true)
  await flush()
  expect(links.map((one) => one.archived)).toEqual([false, true])
  const { link } = links[0]!
  link.tell({ whole: true, change: { rows: [row("a")] }, place: "1" })
  await flush()
  expect(active.list).toHaveBeenLastCalledWith(listed("a"))
  expect(archived.list).not.toHaveBeenCalled()
  link.end({ again: true })
  timing.pass(60_000)
  await flush()
  expect(link.opened.map((one) => one.after)).toEqual([undefined, "1"])
  link.tell({ change: { rows: [row("b", 2)] }, place: "2" })
  await flush()
  expect(active.list).toHaveBeenLastCalledWith(listed("b", "a"))
  expect(links).toHaveLength(2)
  expect(waited).not.toHaveBeenCalled()
  active.stop()
  archived.stop()
  await flush()
  expect(links.map((one) => one.link.listeners)).toEqual([0, 0])
})

it("PL8: a list is shown only once its first copy is whole", async () => {
  const { links, follow } = panel()
  const active = follow(false)
  await flush()
  const { link } = links[0]!
  link.tell({ whole: true, more: true, change: { rows: [row("a")] } })
  await flush()
  expect(active.list).not.toHaveBeenCalled()
  link.tell({ change: { rows: [row("b", 2)] } })
  await flush()
  expect(active.list).toHaveBeenLastCalledWith(listed("b", "a"))
  active.stop()
})

it("[FOLLOW-032|test|one-read-is-one-step] shows what one read tells at once", async () => {
  const { links, follow } = panel()
  const active = follow(false)
  await flush()
  const { link } = links[0]!
  link.tell({ whole: true, change: { rows: [row("a")] }, place: "1" })
  await flush()
  active.list.mockClear()
  link.tell({ more: true, change: { removed: "a" }, place: "2" })
  await flush()
  expect(active.list).not.toHaveBeenCalled()
  link.tell({ change: { rows: [row("b", 2)] }, place: "3" })
  await flush()
  expect(active.list.mock.calls).toEqual([[listed("b")]])
  active.stop()
})

it("PL4: a follow stopped before its first answer applies nothing, and the next one is its own", async () => {
  const { links, follow } = panel()
  const old = follow(false)
  await flush()
  const { link } = links[0]!
  const heard = [...link.served.values()][0]!
  old.stop()
  const next = follow(false)
  await flush()
  heard.part({ whole: true, change: { rows: [row("a")] } })
  heard.ended({ again: false, refusal: refusal("forbidden") })
  await flush()
  expect(old.list).not.toHaveBeenCalled()
  expect(old.failed).not.toHaveBeenCalled()
  expect(links).toHaveLength(2)
  expect(links[1]!.link.listeners).toBe(1)
  next.stop()
})

it("PL3, PL8: a refusal is told in the panel's words and the list is followed again after a pause", async () => {
  let go!: () => void
  const { links, waited, follow } = panel(() => new Promise((done) => (go = done)))
  const archived = follow(true)
  await flush()
  links[0]!.link.end({ again: false, refusal: refusal("conversation_state_unreadable") })
  await flush()
  expect(archived.failed).toHaveBeenCalledWith("state-unreadable", expect.anything())
  expect(waited).toHaveBeenCalledExactlyOnceWith(FOLLOW_RETRY_MS)
  expect(links).toHaveLength(1)
  go()
  await flush()
  expect(links).toHaveLength(2)
  archived.stop()
})

it("PL8: a follow stopped while it waits to come back opens nothing", async () => {
  let go!: () => void
  const { links, follow } = panel(() => new Promise((done) => (go = done)))
  const active = follow(false)
  await flush()
  links[0]!.link.end({
    again: false,
    refusal: refusal("conversation_configuration_changed"),
  })
  await flush()
  expect(active.failed).toHaveBeenCalledWith("configuration-changed", expect.anything())
  active.stop()
  go()
  await flush()
  expect(links).toHaveLength(1)
})

it("PL8: a list the gateway can't send now says so, and says the list again once it is back", async () => {
  const { links, timing, follow } = panel()
  const active = follow(false)
  await flush()
  const { link } = links[0]!
  link.tell({ whole: true, change: { rows: [row("a")] } })
  await flush()
  link.end({ again: true, code: "conversation_state_unreadable" })
  await flush()
  expect(active.failed).toHaveBeenCalledWith("state-unreadable", expect.anything())
  active.list.mockClear()
  timing.pass(60_000)
  link.tell({ whole: true, change: { rows: [row("a")] } })
  await flush()
  expect(active.list).toHaveBeenLastCalledWith(listed("a"))
  active.stop()
})
