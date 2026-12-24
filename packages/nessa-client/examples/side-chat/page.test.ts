// @vitest-environment jsdom
import { readFileSync } from "node:fs"
import { dirname, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import conversationRead from "../../../../protocol/product/samples/conversation-read.json"
import { openNessaPage } from "../../src/entrances/page-client.js"
import { bounds } from "../../src/generated/product.js"

const html = readFileSync(
  resolve(dirname(fileURLToPath(import.meta.url)), "index.html"),
  "utf8",
)

interface Asked {
  readonly id: string
  readonly method: string
  readonly params: {
    readonly method?: string
    readonly params?: Readonly<Record<string, string | boolean>>
    readonly conversationId?: string
    readonly opens?: string
  }
}

const uuid = (last: string) => `00000000-0000-4000-8000-${last.padStart(12, "0")}`
const made = (count: number) => uuid(String(count))
const c1 = uuid("c1")
const c2 = uuid("c2")

function openPage() {
  const asked: Asked[] = []
  const said: string[] = []
  let count = 0
  const frame = document.createElement("iframe")
  document.body.append(frame)
  const view = frame.contentWindow as (Window & typeof globalThis) | null
  if (!view) throw new Error("the frame has no window")
  let hear: (message: unknown) => void = () => {}
  const nessa = openNessaPage({
    port: {
      post: (message) => {
        const ask = message as Asked
        if (ask.id === undefined) said.push(ask.method)
        else asked.push(ask)
      },
      listen: (handler) => {
        hear = handler
      },
    },
    theme: "light",
    wear: () => {},
    random: (bytes) => crypto.getRandomValues(bytes),
  })
  Object.assign(view, { nessa })
  Object.defineProperty(view.crypto, "randomUUID", { value: () => made((count += 1)) })
  Object.defineProperty(view, "setTimeout", {
    value: (run: () => void, ms: number) => setTimeout(run, ms),
  })
  view.document.write(html)
  view.document.close()
  const settle = () => vi.advanceTimersByTimeAsync(0)
  const tell = (data: unknown) => {
    hear(data)
    return settle()
  }
  const last = () => {
    const ask = asked.at(-1)
    if (!ask) throw new Error("the page asked for nothing")
    return ask
  }
  const button = view.document.querySelector("button")
  const answer = (ask: Asked = last(), result: unknown = resultOf(ask)) =>
    tell({ jsonrpc: "2.0", id: ask.id, result })
  const choose = (conversationId: string) =>
    tell({
      jsonrpc: "2.0",
      method: "nessa/command",
      params: { id: "start", reference: { kind: "chat", conversationId } },
    })
  return {
    asked,
    said,
    last,
    tell,
    choose,
    pick: async (conversationId: string, title?: string) => {
      const before = asked.length
      await choose(conversationId)
      if (asked.length > before) await answer(last(), resultOf(last(), title))
    },
    answer,
    refuse: (code: string, ask: Asked = last()) =>
      tell({
        jsonrpc: "2.0",
        id: ask.id,
        error: { code: -32000, message: code, data: { code } },
      }),
    press: () => {
      button?.click()
      return settle()
    },
    offers: () => (button?.hidden ? undefined : button?.textContent),
    says: () => view.document.querySelector('[role="status"]')?.textContent,
  }
}

function resultOf({ method, params }: Asked, title: string | null = null): unknown {
  if (method === "nessa/open") return {}
  const conversationId = params.params?.conversationId
  return params.method === "conversation.read"
    ? { ...conversationRead, conversationId, title }
    : { conversationId }
}

const forks = (asked: readonly Asked[]) =>
  asked.filter((ask) => ask.params.method === "conversation.fork")
const opens = (asked: readonly Asked[]) =>
  asked.filter((ask) => ask.method === "nessa/open")

describe("the side chat page", () => {
  beforeEach(() => {
    vi.useFakeTimers()
  })
  afterEach(() => {
    vi.useRealTimers()
    vi.restoreAllMocks()
    document.body.replaceChildren()
  })

  it("[SIDECHAT-001|test|command-starts-a-side-chat] forks the chat it is told of and opens the fork in its own place", async () => {
    const page = openPage()
    expect(page.said).toEqual(["nessa/ready"])
    await page.tell({
      jsonrpc: "2.0",
      method: "nessa/app-context",
      params: { view: "aside", place: "pane" },
    })
    expect(page.says()).toContain("“Start side chat”")
    await page.pick(c1)
    expect(page.says()).toContain("Starting a side chat…")
    expect(page.last().params).toEqual({
      method: "conversation.fork",
      params: {
        conversationId: made(1),
        requestId: made(2),
        sourceConversationId: c1,
        title: "Side chat",
        side: true,
      },
      atLeastMs: 368_000,
    })
    await page.answer()
    expect(page.last()).toMatchObject({
      method: "nessa/open",
      params: { kind: "chat", conversationId: made(1), opens: "here" },
    })
    await page.answer()
    expect(page.asked).toHaveLength(3)
    expect(page.offers()).toBeUndefined()
  })

  it("[SIDECHAT-002|test|waits-for-the-list] asks again while the window has not listed the fork, and then says so", async () => {
    const page = openPage()
    await page.pick(c1)
    await page.answer()
    for (let left = 50; left > 0; left -= 1) {
      await page.refuse("not_found")
      await vi.advanceTimersByTimeAsync(200)
    }
    expect(opens(page.asked)).toHaveLength(51)
    await page.refuse("not_found")
    expect(page.says()).toContain("Couldn’t open the side chat here")
    expect(page.offers()).toBe("Try again")
    expect(forks(page.asked)).toHaveLength(1)
  })

  it("[SIDECHAT-002|test|person-went-elsewhere] offers to open the fork when it may not move the window", async () => {
    const page = openPage()
    await page.pick(c1)
    await page.answer()
    await page.refuse("not_focused")
    expect(page.says()).toContain("Your side chat is ready")
    expect(page.offers()).toBe("Open side chat")
    await page.press()
    expect(opens(page.asked)).toHaveLength(2)
    expect(forks(page.asked)).toHaveLength(1)
  })

  it("[SIDECHAT-002|test|says-what-to-turn-on] names the permission that is off", async () => {
    const copying = openPage()
    await copying.pick(c1)
    await copying.refuse("forbidden")
    expect(copying.says()).toContain("“Use all your chats”")
    const opening = openPage()
    await opening.pick(c1)
    await opening.answer()
    await opening.refuse("forbidden")
    expect(opening.says()).toContain("“Open chats and web pages in Nessa’s window”")
    expect(opening.offers()).toBe("Try again")
    await opening.press()
    expect(opens(opening.asked)).toHaveLength(2)
  })

  it("[SIDECHAT-002|test|retry-makes-one-fork] asks for the same fork until it is refused for good", async () => {
    const page = openPage()
    await page.pick(c1)
    await page.refuse("app_session_closed")
    expect(page.says()).toContain("Your chat is unchanged")
    await page.press()
    await page.refuse("conversation_storage_unavailable")
    await page.press()
    await page.refuse("conversation_not_found")
    await page.press()
    await page.answer()
    expect(forks(page.asked).map((ask) => ask.params.params?.conversationId)).toEqual([
      made(1),
      made(1),
      made(1),
      made(3),
    ])
  })

  it("[SIDECHAT-002|test|retry-makes-one-fork] opens a fork whose outcome the gateway cannot say, and starts over when there is none", async () => {
    const page = openPage()
    await page.pick(c1)
    await page.refuse("submission_unresolved")
    expect(page.last().params).toMatchObject({ conversationId: made(1), opens: "here" })
    for (let left = 50; left > 0; left -= 1) {
      await page.refuse("not_found")
      await vi.advanceTimersByTimeAsync(200)
    }
    await page.refuse("not_found")
    expect(page.says()).toContain("Couldn’t start the side chat")
    await page.press()
    await page.answer()
    expect(page.last().params.params?.conversationId).toBe(made(3))
  })

  it("[SIDECHAT-002|test|picked-twice-makes-one] makes one side chat when the same chat is picked again while it starts", async () => {
    const page = openPage()
    await page.pick(c1)
    await page.pick(c1)
    expect(forks(page.asked)).toHaveLength(1)
    await page.answer()
    await page.refuse("not_focused")
    await page.pick(c1)
    expect(forks(page.asked)).toHaveLength(2)
  })

  it("[SIDECHAT-001|test|named-after-its-chat] names the side chat after its chat, within the longest title", async () => {
    const titleOf = async (title: string) => {
      const page = openPage()
      await page.choose(c1)
      expect(page.last().params).toEqual({
        method: "conversation.read",
        params: { conversationId: c1 },
      })
      await page.answer(page.last(), resultOf(page.last(), title))
      return forks(page.asked).at(-1)?.params.params?.title
    }
    expect(await titleOf("Fix the retry")).toBe("Side chat: Fix the retry")
    expect(await titleOf("Side chat: Fix the retry")).toBe("Side chat: Fix the retry")
    const room = bounds.maxConversationRenameCharacters - "Side chat: ".length
    const exact = "😀".repeat(room)
    expect(await titleOf(exact)).toBe(`Side chat: ${exact}`)
    expect(await titleOf(`${exact}é`)).toBe(`Side chat: ${"😀".repeat(room - 1)}…`)
    const word = "a".repeat(room - 2)
    expect(await titleOf(`${word} bbbb`)).toBe(`Side chat: ${word}…`)
    const sentence = "a".repeat(room - 3)
    expect(await titleOf(`${sentence}. Can you`)).toBe(`Side chat: ${sentence}…`)
  })

  it("[SIDECHAT-001|test|named-after-its-chat] still starts one when the title cannot be read", async () => {
    const page = openPage()
    await page.choose(c1)
    await page.refuse("conversation_storage_unavailable")
    expect(page.last().params.params?.title).toBe("Side chat")
  })

  it("[SIDECHAT-002|test|newest-pick-opens] forks only the chat picked last while the first one's title is read", async () => {
    const page = openPage()
    await page.choose(c1)
    const first = page.last()
    await page.pick(c2)
    await page.answer(first)
    expect(
      forks(page.asked).map((ask) => ask.params.params?.sourceConversationId),
    ).toEqual([c2])
  })

  it("[SIDECHAT-002|test|newest-pick-opens] opens only the chat picked last", async () => {
    const page = openPage()
    await page.pick(c1)
    const first = page.last()
    await page.pick(c2)
    const second = page.last()
    await page.answer(first)
    expect(opens(page.asked)).toHaveLength(0)
    await page.answer(second)
    expect(opens(page.asked).map((ask) => ask.params.conversationId)).toEqual([made(3)])
  })
})
