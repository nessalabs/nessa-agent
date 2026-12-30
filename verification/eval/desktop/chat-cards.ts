import assert from "node:assert/strict"
import type { Page } from "playwright"
import { waitFor, type CheckContext } from "../src/index.ts"
import { sampleWindow, type Engine } from "./sample-window.ts"

const CARD = "[data-chat-card-surface]"
const WARM_MS = 400
const SHOWS_MS = 300
const SWAP_MS = 100
const LISTED = ["trace-ids", "reconnect-storm", "rate-limit"]

export const cardOf = (page: Page) => page.locator(CARD)

export const cardRow = (page: Page, kind: string) =>
  cardOf(page).locator(`[data-chat-card-row="${kind}"]`)

async function boxOf(page: Page, selector: string) {
  const box = await page.locator(selector).first().boundingBox()
  assert.ok(box, `${selector} is drawn`)
  return box
}

const chatOf = (page: Page) =>
  cardOf(page).evaluateAll((cards) => cards.map((each) => each.ariaLabel))

export async function restOn(
  page: Page,
  anchor: string,
  title: string,
  abort: AbortSignal,
) {
  await page.locator(anchor).first().scrollIntoViewIfNeeded()
  const box = await boxOf(page, anchor)
  const at = { x: box.x + Math.min(60, box.width / 2), y: box.y + box.height / 2 }
  await page.mouse.move(at.x, at.y, { steps: 3 })
  await waitFor(
    () => chatOf(page),
    (shown) => shown.length === 1 && shown[0] === `About ${title}`,
    abort,
    `the card of ${title}`,
  )
  return at
}

async function newTabAndChatsPage(
  engine: Engine,
  people: CheckContext["people"],
  abort: AbortSignal,
) {
  const page = await sampleWindow(engine, { people }, "issues", ".issues-side")
  await page.locator(".issues-side").getByText("gateway", { exact: true }).click()
  await page.getByRole("button", { name: "Add", exact: true }).click()
  const anchor = (chat: string) => `.project-new-tab-row[data-chat-card="${chat}"]`
  const { x, y } = await restOn(
    page,
    anchor("reconnect-storm"),
    "Reconnect storm after sleep",
    abort,
  )
  const card = await boxOf(page, CARD)
  assert.ok(x < card.x || x > card.x + card.width, "the card is beside the pointer")
  const next = await boxOf(page, anchor("rate-limit"))
  for (let down = y; down < next.y + next.height / 2; down += 4)
    await page.mouse.move(x, down)
  await waitFor(
    () => chatOf(page),
    (shown) => shown[0] === "About Rate limit headers",
    abort,
    "the next chat's card in a new tab's recent chats",
  )

  await page
    .getByRole("button", { name: /^Chats/ })
    .first()
    .click()
  const row = await boxOf(page, '.project-chats-row[data-chat="rate-limit"]')
  await page.mouse.move(row.x + 60, row.y + row.height / 2, { steps: 3 })
  await page.waitForTimeout(SHOWS_MS * 2)
  assert.equal(await cardOf(page).count(), 0, "no card in the Chats page")
}

async function watchSwaps(page: Page) {
  await page.evaluate((card) => {
    const stamp = () => new Event("now").timeStamp
    const label = () => document.querySelector(card)?.ariaLabel ?? ""
    const state = { on: "", at: 0, waits: [] as number[], seen: label() }
    document.addEventListener("pointerover", ({ target, timeStamp }) => {
      const row = target instanceof Element ? target.closest("[data-chat-card]") : null
      const chat = row?.getAttribute("data-chat-card") ?? ""
      if (chat !== state.on) Object.assign(state, { on: chat, at: timeStamp })
    })
    new MutationObserver(() => {
      const shown = label()
      if (shown === state.seen) return
      state.waits.push(stamp() - state.at)
      state.seen = shown
    }).observe(document.body, { subtree: true, childList: true, attributes: true })
    Object.assign(window, { chatCardSwaps: state.waits })
  }, CARD)
  return () =>
    page.evaluate(() => (window as unknown as { chatCardSwaps: number[] }).chatCardSwaps)
}

export async function chatCardDownTheList(
  engine: Engine,
  { people, abort }: Pick<CheckContext, "people" | "abort">,
) {
  const page = await sampleWindow(
    engine,
    { people },
    "sidebar",
    '.workspace-thread-row[data-chat-card="rate-limit"]',
  )
  const anchor = (chat: string) => `.workspace-thread-row[data-chat-card="${chat}"]`
  const rows = await page
    .locator(".workspace-thread-row[data-chat-card]")
    .evaluateAll((all) =>
      all.map((each) => ({
        chat: each.getAttribute("data-chat-card") ?? "",
        title:
          (
            each.querySelector(".workspace-shimmer") ??
            each.querySelector(".desktop-list-row-label")
          )?.textContent ?? "",
      })),
    )
  const from = rows.findIndex((row) => row.chat === LISTED[0])
  const to = rows.findIndex((row) => row.chat === LISTED[2])
  assert.ok(from >= 0 && to > from, `the sample lists ${LISTED.join(", ")}`)
  const listed = rows.slice(from, to + 1)

  const { x } = await restOn(page, anchor(listed[0].chat), listed[0].title, abort)
  const swaps = await watchSwaps(page)
  for (const [at, { chat, title }] of listed.entries()) {
    const row = await boxOf(page, anchor(chat))
    if (at > 0) {
      const before = await boxOf(page, anchor(listed[at - 1].chat))
      for (let y = before.y + before.height / 2; y < row.y + row.height / 2; y += 4)
        await page.mouse.move(x, y)
      await waitFor(
        () => chatOf(page),
        (shown) => shown[0] === `About ${title}`,
        abort,
        `${title}'s card on moving straight down`,
      )
    }
    const card = await boxOf(page, CARD)
    assert.ok(card.x >= row.x + row.width, `${title}'s card is beside the list`)
    assert.ok(card.y >= 0 && card.y + card.height <= 800, `${title}'s card is inside`)
  }
  const waits = (await swaps()).toSorted((one, other) => one - other)
  assert.equal(waits.length, listed.length - 1, "one swap for each chat passed")
  const slowest = Math.round(waits.at(-1) ?? 0)
  assert.ok(waits[Math.floor(waits.length / 2)] < SWAP_MS, `a swap took ${slowest} ms`)

  const words = async (kind: string, expected: string) => {
    await waitFor(
      () => cardRow(page, kind).allInnerTexts(),
      (texts) => texts.some((text) => text.replaceAll(/\s+/g, " ").includes(expected)),
      abort,
      `"${expected}" on the ${kind} row`,
    )
  }
  await restOn(page, anchor(LISTED[0]), rows[from].title, abort)
  await words("pull", "Safari tests failed")

  const inside = await boxOf(page, `${CARD} [data-chat-card-row="pull"]`)
  await page.mouse.move(inside.x + 40, inside.y + inside.height / 2, { steps: 12 })
  await page.waitForTimeout(WARM_MS)
  assert.deepEqual(
    await chatOf(page),
    [`About ${rows[from].title}`],
    "the card stays while the pointer is in it",
  )
  await page.keyboard.press("Escape")
  await waitFor(
    () => cardOf(page).count(),
    (count) => count === 0,
    abort,
    "Escape to close the card",
  )
  await newTabAndChatsPage(engine, people, abort)
  console.log(
    `${engine}: ${listed.length} chats down the list, slowest swap ${slowest} ms`,
  )
}
