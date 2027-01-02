import assert from "node:assert/strict"
import { waitFor, type CheckContext } from "../src/index.ts"
import { startPreviewServer } from "./preview-server.ts"

export type Engine = "chromium" | "webkit"

const PAGES = [
  { name: "People", action: "Invite…", searchFills: false },
  { name: "Groups", action: "New group…", searchFills: true },
] as const

export async function actionsSitBesideTheTitle(
  engine: Engine,
  { people, abort }: Pick<CheckContext, "people" | "abort">,
): Promise<void> {
  const preview = await startPreviewServer(abort)
  try {
    const window = await people.owner.window(engine)
    try {
      const browser = window.page.context().browser()
      assert.ok(browser, "browser handle available")
      const context = await browser.newContext({ viewport: { width: 1200, height: 800 } })
      try {
        const page = await context.newPage()
        await page.goto(new URL("/settings-preview.html?view=people", preview.url).href, {
          timeout: 60_000,
        })
        for (const { name, action, searchFills } of PAGES) {
          await page.locator(".settings-nav-item", { hasText: name }).click()
          const button = page.getByRole("button", { name: action, exact: true })
          await button.waitFor({ timeout: 15_000 })
          const boxOf = async (what: string, target: ReturnType<typeof page.locator>) => {
            const box = await target.boundingBox()
            assert.ok(box, `${name}: ${what} is drawn`)
            return box
          }
          const middle = (box: { y: number; height: number }) => box.y + box.height / 2
          const misplaced = async () => {
            const title = await boxOf("the title", page.locator(".settings-title"))
            const pressed = await boxOf("the button", button)
            const card = await boxOf("the list", page.locator(".teams-card").first())
            const searched = await boxOf(
              "the search",
              page.locator(".teams-people-search").first(),
            )
            const end = card.x + card.width
            const isCentred = Math.abs(middle(pressed) - middle(title)) <= 2
            const isEnding = Math.abs(pressed.x + pressed.width - end) <= 1
            const isSearchPlaced =
              (searchFills ? Math.abs(searched.x - card.x) <= 1 : searched.x > card.x) &&
              Math.abs(searched.x + searched.width - end) <= 1
            return [
              ...(isCentred
                ? []
                : [`centred at ${middle(pressed)}, the title at ${middle(title)}`]),
              ...(isEnding
                ? []
                : [`ends at ${pressed.x + pressed.width}, the list at ${end}`]),
              ...(isSearchPlaced
                ? []
                : [
                    `search is ${searched.width} wide at ${searched.x}, the list ${card.width} at ${card.x}`,
                  ]),
            ]
          }
          await waitFor(
            misplaced,
            (found) => found.length === 0,
            abort,
            `${name}: ${action} centred beside the title and ending with the list`,
          )
        }
      } finally {
        await context.close()
      }
    } finally {
      await window.close()
    }
  } finally {
    await preview.close()
  }
}
