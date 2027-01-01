import assert from "node:assert/strict"
import type { Locator, Page } from "playwright"
import { waitFor, type CheckContext } from "../src/index.ts"
import { BAR, loadAgain, openPage, openWindow, type Engine } from "./browser-bookmark.ts"
import { newChat, sendText } from "../src/client-steps.ts"

const EARLIER = [
  ["https://news.test/", "News", "Bookmarks"],
  ["https://docs.test/rust", "Rust", "Reading"],
  ["https://blog.test/a", "Blog", "Reading"],
  ["https://mail.test/", "Mail", "Bookmarks"],
].map(([url, name, folder], at) => ({ id: `old-${at}`, url, name, folder }))

const rowOf = (page: Page, name: string) =>
  page
    .locator(".project-bookmarks-item")
    .filter({ has: page.getByText(name, { exact: true }) })
    .first()

export const bookmarksShown = (page: Page) =>
  page.locator(".project-bookmarks-item").evaluateAll((rows) =>
    rows.map((row) => {
      const level = getComputedStyle(row).getPropertyValue("--bookmark-level")
      const name = row.querySelector(".desktop-list-row-label")?.textContent ?? "?"
      return `${"> ".repeat(Number(level))}${name}`
    }),
  )

async function carry(
  page: Page,
  from: Locator,
  to: Locator,
  { down, aside = 0 }: { readonly down: number; readonly aside?: number },
): Promise<void> {
  const start = await from.boundingBox()
  const end = await to.boundingBox()
  assert.ok(start && end)
  const x = start.x + 200
  await page.mouse.move(x, start.y + start.height / 2)
  await page.mouse.down()
  await page.mouse.move(x + aside, end.y + end.height * down, { steps: 12 })
}

export async function showBookmarks(page: Page): Promise<void> {
  await page.locator(BAR).hover({ position: { x: 100, y: 16 } })
  await page.locator(BAR).getByRole("button", { name: "More", exact: true }).click()
  await page.getByRole("menuitem", { name: "Bookmarks", exact: true }).press("Enter")
  await page.getByRole("menuitem", { name: "Show all bookmarks" }).click()
  await page.getByRole("heading", { name: "Bookmarks" }).waitFor()
}

export async function headerStays(engine: Engine, context: CheckContext): Promise<void> {
  const many = Array.from({ length: 40 }, (_, at) => ({
    id: `old-${at}`,
    url: `https://site${at}.test/`,
    name: `Site ${at}`,
    folder: "Bookmarks",
  }))
  const opened = await openWindow(engine, context, many)
  const { page } = opened
  await openPage(page, "one.test/start")
  await showBookmarks(page)
  await rowOf(page, "Site 39").waitFor({ state: "attached" })
  const title = page.getByRole("heading", { name: "Bookmarks" })
  const list = page.locator(".project-bookmarks .project-chats-scroll")
  const before = await title.boundingBox()

  await list.evaluate((box) => box.scrollTo(0, 48 * 20))
  assert.deepEqual(await title.boundingBox(), before, "the title stays")
  const search = page.getByRole("searchbox", { name: "Search bookmarks" })
  await search.fill("site")
  await waitFor(
    () => list.evaluate((box) => box.scrollTop),
    (top) => top === 0,
    context.abort,
    "the results to start at the top",
  )
  await search.fill("")

  await list.evaluate((box) => box.scrollTo(0, 48 * 20))
  const from = await rowOf(page, "Site 25").boundingBox()
  const box = await list.boundingBox()
  assert.ok(from && before && box)
  await page.mouse.move(from.x + 200, from.y + 24)
  await page.mouse.down()
  await page.mouse.move(from.x + 200, before.y + 10, { steps: 6 })
  const gap = page.locator(".project-bookmarks-gap")
  await waitFor(
    async () => {
      const [line, top] = await Promise.all([
        gap.boundingBox(),
        list.evaluate((scroller) => scroller.scrollTop),
      ])
      return { line: line?.y ?? 0, top }
    },
    ({ line, top }) => line >= box.y - 48 && top < 48 * 20,
    context.abort,
    "the list to scroll up under the carried row, aiming at what is seen",
  )
  await page.keyboard.press("Escape")
  await page.mouse.up()
  assert.deepEqual(opened.errors(), [])
}

export async function bookmarksPage(
  engine: Engine,
  context: CheckContext,
): Promise<void> {
  const { abort, people, world } = context
  const client = await people.owner.app()
  const agent = world.agent("codex")
  const opened = await openWindow(engine, context, EARLIER)
  const { page } = opened

  const kept = async () => {
    const { items } = await client.window.listBookmarks({})
    const levels = new Map<string | undefined, number>([[undefined, 0]])
    return items.map((item) => {
      const level = levels.get(item.folderId) ?? -1
      levels.set(item.itemId, level + 1)
      return `${"> ".repeat(level)}${item.name}`
    })
  }
  const both = async (want: readonly string[], what: string) => {
    await waitFor(
      async () => JSON.stringify([await bookmarksShown(page), await kept()]),
      (now) => now === JSON.stringify([want, want]),
      AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
      `${what}: ${want.join(" | ")}`,
    )
  }
  const showAll = () => showBookmarks(page)

  await openPage(page, "one.test/start")
  await showAll()
  await both(["News", "Reading", "> Rust", "> Blog", "Mail"], "the earlier ones")
  const left = await page.evaluate(() =>
    window.localStorage.getItem("nessa.browser-bookmarks"),
  )
  assert.equal(left, null, "the window forgot what it carried over")

  await page.getByRole("button", { name: "New folder" }).click()
  const naming = page.getByLabel("Folder name")
  await waitFor(
    () => naming.evaluate((field) => field === document.activeElement),
    (focused) => focused,
    abort,
    "the new folder's name to have the caret",
  )
  await page.keyboard.type("Work")
  await page.keyboard.press("Enter")
  await both(
    ["Work", "News", "Reading", "> Rust", "> Blog", "Mail"],
    "a new folder comes first",
  )

  await carry(page, rowOf(page, "Mail"), rowOf(page, "Work"), { down: 0.5 })
  await page.locator(".project-bookmarks-item[data-into]").waitFor()
  await page.mouse.up()
  await both(
    ["Work", "> Mail", "News", "Reading", "> Rust", "> Blog"],
    "a bookmark dropped on a folder goes in",
  )
  assert.equal(await page.locator(".project-bookmarks").count(), 1, "nothing was opened")

  await carry(page, rowOf(page, "Reading"), rowOf(page, "Work"), { down: 0.05 })
  await page.locator(".project-bookmarks-gap").waitFor()
  await page.keyboard.press("Escape")
  await page.mouse.up()
  await page.locator(".project-bookmarks-gap").waitFor({ state: "detached" })
  await both(
    ["Work", "> Mail", "News", "Reading", "> Rust", "> Blog"],
    "Escape puts it back",
  )

  await carry(page, rowOf(page, "Reading"), rowOf(page, "Work"), { down: 0.05 })
  await page.mouse.up()
  await both(
    ["Reading", "> Rust", "> Blog", "Work", "> Mail", "News"],
    "a folder moves with all it holds",
  )

  await carry(page, rowOf(page, "Rust"), rowOf(page, "Mail"), { down: 0.9, aside: -24 })
  await page.mouse.up()
  await both(
    ["Reading", "> Blog", "Work", "> Mail", "Rust", "News"],
    "carried to the side it leaves the folder",
  )

  await rowOf(page, "Rust").locator(".project-bookmarks-row").press("Alt+ArrowUp")
  await both(["Reading", "> Blog", "Rust", "Work", "> Mail", "News"], "a key moves it up")
  await waitFor(
    () => rowOf(page, "Rust").evaluate((row) => row.contains(document.activeElement)),
    (focused) => focused,
    abort,
    "the moved row to keep the keyboard",
  )

  await agent.queueTurn({
    steps: [
      {
        do: "tool",
        title: "list_bookmarks",
        call: { server: "nessa-bookmarks", tool: "list_bookmarks", arguments: {} },
        save: "before",
      },
      {
        do: "tool",
        title: "change_bookmarks",
        call: {
          server: "nessa-bookmarks",
          tool: "change_bookmarks",
          arguments: {
            steps: [
              { kind: "add", itemId: "tools", name: "Tools" },
              {
                kind: "add",
                name: "Charts",
                url: "https://charts.test/",
                folderId: "tools",
              },
              { kind: "move", itemId: "${before.items.0.itemId}", folderId: "tools" },
            ],
          },
        },
        save: "after",
      },
      { do: "text", chunks: ["Sorted: ${after.revision}"] },
      { do: "end" },
    ],
  })
  const chat = await newChat(client, { agent: agent.kind })
  await sendText(client, chat.sessionId, "sort my bookmarks")
  await both(
    ["Rust", "Work", "> Mail", "News", "Tools", "> Charts", "> Reading", "> > Blog"],
    "what an agent arranged shows at once",
  )

  await page.getByRole("searchbox", { name: "Search bookmarks" }).fill("test blog")
  await waitFor(
    () => bookmarksShown(page),
    (rows) => rows.join() === "Blog",
    abort,
    "the search to find it by its address",
  )
  await page.keyboard.press("Escape")

  await rowOf(page, "Tools").locator(".project-bookmarks-row").press("Delete")
  const asked = page.getByRole("dialog", { name: "Delete “Tools”?" })
  await asked.getByText("2 bookmarks").waitFor()
  await asked.getByRole("button", { name: "Delete folder" }).click()
  await both(["Rust", "Work", "> Mail", "News"], "a folder goes with all it holds")

  const iconOf = (name: string) =>
    rowOf(page, name).locator(".desktop-list-row-leading > img")
  assert.equal(await iconOf("News").count(), 0, "a site never visited has no icon")
  const bar = await page
    .locator(".project-bookmarks .project-chats-scroll")
    .evaluate((list) => getComputedStyle(list, "::-webkit-scrollbar").width)
  assert.equal(bar, "8px", "the scroll bar is the slim one")

  await rowOf(page, "News").locator(".project-bookmarks-row").click()
  await page.locator(`${BAR} [data-url="https://news.test/"]`).waitFor()
  await showAll()
  await both(["Rust", "Work", "> Mail", "News"], "the page comes back as it was")
  await iconOf("News").waitFor()

  await loadAgain(page)
  await openPage(page, "one.test/start")
  await showAll()
  await iconOf("News").waitFor()
  assert.equal(await iconOf("Mail").count(), 0, "only the visited site has one")
  assert.deepEqual(opened.errors(), [])
}
