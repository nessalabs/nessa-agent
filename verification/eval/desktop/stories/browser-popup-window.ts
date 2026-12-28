import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  keyInPage,
  livePages,
  openWindowInPage,
  projectChatInWindow,
  shownPage,
} from "../linked-pages.ts"

const SHOP = "https://shop.test/"
const SIGN_IN = "https://accounts.sign-in.test/start"
const LONG = `https://accounts.sign-in.test.${"a-very-long-name.".repeat(9)}real-site.test/`

const boxOf = (page: Page, of: string) =>
  page
    .locator(of)
    .last()
    .evaluate((element) => {
      const { left, top, width, height } = element.getBoundingClientRect()
      return { left, top, width, height }
    })

export default story(
  {
    rule: "POPWIN-001",
    scenario: "browser-popup-window",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const window = await people.owner.window("chromium", { host: "desktop" })
    const { page } = window
    const reply = `It is in [the shop](${SHOP}).`
    await projectChatInWindow(page, owner, world.agent("codex"), reply, abort)
    await page.getByRole("link", { name: "the shop" }).click()
    const popped = await shownPage(page, SHOP, abort)
    const frame = page.locator("[data-popup-window]")
    const close = frame.getByRole("button", { name: "Close window" })
    const placed = (key: string, there: boolean, what: string) =>
      waitFor(
        () => livePages(page),
        (each) => {
          const one = each.find((each) => each.key === key)
          return one !== undefined && (one.bounds !== null) === there
        },
        abort,
        what,
      )

    const inPopUp = await openWindowInPage(page, popped.key, SIGN_IN, [480, 420])
    await placed(inPopUp, true, "a sign-in window inside the link pop-up")
    assert.ok(await page.locator("[data-link-preview]").isVisible())
    await close.click()
    await placed(popped.key, true, "the link pop-up's page to come back")

    await keyInPage(page, popped.key, "Enter")
    await page.locator("[data-link-preview]").waitFor({ state: "detached" })
    const shop = await shownPage(page, SHOP, abort)

    const signIn = await openWindowInPage(page, shop.key, SIGN_IN, [480, 420])
    await placed(signIn, true, "the sign-in window to be drawn")
    await placed(shop.key, false, "the page under it to be out of its way")
    await frame.getByText("accounts.sign-in.test", { exact: true }).waitFor()
    const [native, slot, window_, room] = await Promise.all([
      shownPage(page, SIGN_IN, abort).then(({ bounds }) => bounds),
      boxOf(page, ".browser-popup-page"),
      boxOf(page, ".browser-popup"),
      boxOf(page, ".workspace-browser-page"),
    ])
    assert.deepEqual(native, slot, "the site's page fills its frame")
    assert.deepEqual(
      [slot.width, slot.height],
      [480, 420],
      "it has the size it asked for",
    )
    assert.ok(window_.width < room.width && window_.height < room.height)

    await close.click()
    await frame.waitFor({ state: "detached" })
    await placed(shop.key, true, "the page under it to come back")
    assert.deepEqual(
      (await livePages(page)).map(({ key, loads }) => [key, loads]),
      [[shop.key, shop.loads]],
      "only the sign-in window closed, and the page never loaded again",
    )

    const long = await openWindowInPage(page, shop.key, LONG, [5_000, 5_000])
    await placed(long, true, "the large window to be drawn")
    await frame.locator("bdi", { hasText: "real-site.test" }).waitFor()
    const ends = await frame.locator(".browser-popup-host").evaluate((host) => {
      const name = host.querySelector("bdi")
      if (!name) return null
      return {
        cut: name.getBoundingClientRect().left < host.getBoundingClientRect().left,
        end:
          name.getBoundingClientRect().right <= host.getBoundingClientRect().right + 0.5,
      }
    })
    assert.deepEqual(ends, { cut: true, end: true }, "a long address keeps its end")
    const [large, around] = await Promise.all([
      boxOf(page, ".browser-popup"),
      boxOf(page, ".workspace-browser-page"),
    ])
    assert.ok(
      large.left > around.left &&
        large.top > around.top &&
        large.left + large.width < around.left + around.width &&
        large.top + large.height < around.top + around.height,
      "a large window stays inside its page",
    )
    await page.getByRole("button", { name: "Web address" }).last().click()
    await page.getByRole("combobox", { name: "Web address" }).fill("other.test")
    await page.getByRole("listbox", { name: "Go to" }).waitFor()
    await placed(long, false, "the address list to be seen over the large window")
    await page.keyboard.press("Escape")
    await placed(long, true, "the large window to come back")

    await close.click()
    await placed(shop.key, true, "the page to come back again")
    assert.deepEqual(window.errors(), [])
  },
)
