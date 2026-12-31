import { expect, it, vi } from "vitest"
import type { Told } from "../model/page"
import { foundDatabases } from "./found-databases"

const shop = {
  source: "shop.db",
  engine: "sqlite",
  name: "shop.db",
  isHere: true,
} as const
const found = (...items: readonly (typeof shop)[]): Told => ({
  told: "found",
  databases: { items, hasMore: false },
})

const asked = () => {
  const answers: ((told: Told) => void)[] = []
  const ask = vi.fn(() => new Promise<Told>((tell) => answers.push(tell)))
  const next = async (told: Told) => {
    await vi.waitFor(() => expect(answers.length).toBeGreaterThan(0))
    answers.shift()?.(told)
    await Promise.resolve()
  }
  const all = foundDatabases({ ask })
  return { ask, next, source: all.source, chat: all.chat("chat") }
}

it("[DATABASE-009|test|made-during-the-chat] knows of a database made since it last looked", async () => {
  const { chat, next } = asked()
  const heard = vi.fn()
  chat.subscribe(heard)
  await next(found())
  expect(chat.snapshot()).toBe(false)
  await vi.waitFor(() => {
    void chat.look()
    return next(found(shop))
  })
  await vi.waitFor(() => expect(chat.snapshot()).toBe(true))
  expect(heard).toHaveBeenCalledTimes(1)
})

it("[DATABASE-009|test|made-during-the-chat] keeps what it knew when looking fails, and looks one at a time", async () => {
  const { chat, next, ask } = asked()
  chat.subscribe(() => {})
  void chat.look()
  void chat.look()
  expect(ask).toHaveBeenCalledTimes(1)
  await next(found(shop))
  await next({ told: "refused", why: "unanswered" })
  await vi.waitFor(() => expect(chat.snapshot()).toBe(true))
  expect(ask).toHaveBeenCalledTimes(2)
})

it("[DATABASE-009|test|made-during-the-chat] shows the button for what the page found", async () => {
  const { chat, next, source } = asked()
  chat.subscribe(() => {})
  await next(found())
  const page = source.ask("chat", "view", { ask: 1, about: "find" })
  await next(found(shop))
  expect(await page).toEqual(found(shop))
  expect(chat.snapshot()).toBe(true)
})

it("[OWNDATA-008|test|what-has-no-copy] shows the button when all it knows is missing", async () => {
  const { chat, next } = asked()
  chat.subscribe(() => {})
  const missing = {
    path: "dev.db",
    source: "dev.db",
    missing: "in_use",
    canSetBack: true,
  } as const
  const copies = { items: [missing], hasMore: false }
  await next({ told: "found", databases: { items: [], hasMore: false, copies } })
  await vi.waitFor(() => expect(chat.snapshot()).toBe(true))
})
