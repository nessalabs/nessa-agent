import assert from "node:assert/strict"
import type { Page } from "playwright"
import { waitFor, type CheckContext } from "../src/index.ts"
import { commandKey } from "../src/command-key.ts"

export type Engine = "chromium" | "webkit"

const BAR = ".project-browser:not([hidden]) .workspace-browser-toolbar"
const SURFACE = `${BAR} .browser-address-surface`
const ROWS = `${SURFACE} [role="listbox"]`

export async function installVisitedBrowser(page: Page, color: string): Promise<void> {
  await page.evaluate((top) => {
    const win = window as unknown as Record<string, unknown>
    let hold: Promise<void> = Promise.resolve()
    win.__holdPicture = () => {
      hold = new Promise((release) => {
        win.__givePicture = release
      })
    }
    win.__fakeBrowser = async (_: string, action: { kind: string; full?: boolean }) => {
      if (action.kind === "place" || action.kind === "close") return null
      if (action.kind === "snapshot") await hold
      return {
        url: "https://shop.test/home",
        favicon: null,
        faviconSettled: true,
        title: "Shop",
        color: top,
        audible: false,
        snapshot:
          action.kind === "snapshot"
            ? "data:image/gif;base64,R0lGODlhAQABAAAAACwAAAAAAQABAAA="
            : null,
        canGoBack: false,
        canGoForward: false,
        passkeyAsks: 0,
      }
    }
    win.__fakeBrowserEveryday = (query: { kind: string }) =>
      Promise.resolve(
        query.kind === "historyList"
          ? {
              kind: "visits",
              more: false,
              rows: ["News", "Mail", "Guide"].map((title, at) => ({
                id: title,
                url: `https://${title.toLowerCase()}.test/`,
                title,
                at,
              })),
            }
          : { kind: "ok" },
      )
  }, color)
}

export async function openVisitedPage(page: Page): Promise<void> {
  await page.locator(".issues-side .issues-side-new").click()
  const field = page.locator(".project-new-tab-field input")
  await field.waitFor()
  await field.fill("shop.test/home")
  await page.keyboard.press("Enter")
  await page.locator(`${BAR}[data-page-ink]`).waitFor()
}

const RESTS = [
  "Back",
  "Forward",
  "Reload",
  "Web address",
  "Bookmark this page",
  "Downloads",
  "Private browsing",
  "More",
]

const measure = (page: Page) =>
  page.evaluate(
    ([bar, surface, rows]) => {
      const rect = (selector: string) => {
        const box = document.querySelector(selector)?.getBoundingClientRect()
        return box
          ? { left: box.left, top: box.top, right: box.right, bottom: box.bottom }
          : null
      }
      const ink = (selector: string) => {
        const found = document.querySelector(selector)
        return found ? getComputedStyle(found).color : ""
      }
      const luma = (color: string) => {
        const canvas = document.createElement("canvas").getContext("2d")
        if (!canvas) throw new Error("no canvas to read a colour with")
        canvas.fillStyle = color
        canvas.fillRect(0, 0, 1, 1)
        const [red = 0, green = 0, blue = 0] = canvas.getImageData(0, 0, 1, 1).data
        return (red * 0.2126 + green * 0.7152 + blue * 0.0722) / 255
      }
      const ground = document.querySelector(surface)
      const field = rect(`${bar} input`)
      const top = (box: { left: number; top: number; bottom: number } | null) =>
        box
          ? document
              .elementFromPoint(box.left + 4, (box.top + box.bottom) / 2)
              ?.closest("input, button")?.tagName
          : undefined
      const inkNames = [
        "--desktop-muted",
        "--desktop-faint",
        "--desktop-hover-strong",
        "--desktop-press",
        "--desktop-focus-ring",
        "--desktop-focus-outline",
        "--desktop-private-ink",
      ]
      const styleOf = (selector: string) => {
        const found = document.querySelector(selector)
        return found ? getComputedStyle(found) : null
      }
      const app = styleOf(".project-browser:not([hidden])")
      const inBox = styleOf(`${bar} .browser-address-box`)
      const shown = Array.from(document.querySelectorAll(`${bar} button`))
        .filter((each) => each.checkVisibility({ opacityProperty: true }))
        .map((each) => each.getAttribute("aria-label") ?? "")
      const neighbours = Array.from(
        document.querySelectorAll(`${bar} > .desktop-icon-button`),
      )
        .filter((each) => each.checkVisibility({ opacityProperty: true }))
        .map((each) => each.getBoundingClientRect())
      return {
        pageInks: inkNames.filter(
          (name) => app?.getPropertyValue(name) !== inBox?.getPropertyValue(name),
        ),
        glyph: rect(`${bar} .browser-address > .browser-address-row-icon`),
        neighbours: neighbours.map(({ left, right }) => ({ left, right })),
        bar: rect(bar),
        box: rect(`${bar} .browser-address-box`),
        surface: rect(surface),
        rows: rect(rows),
        held: document.querySelector(rows)?.hasAttribute("data-browser-held") ?? false,
        ground: ground ? luma(getComputedStyle(ground).backgroundColor) : -1,
        text: luma(ink(`${bar} input`)),
        row: luma(ink(`${rows} .browser-address-row-main`)),
        textLeft: field?.left ?? -1,
        titleLeft: rect(`${rows} .browser-address-row-main`)?.left ?? -2,
        fieldOnTop: top(field),
        shown,
        focused: document.activeElement?.getAttribute("aria-label") ?? "",
      }
    },
    [BAR, SURFACE, ROWS] as const,
  )

export async function addressFieldIsOneSurface(
  engine: Engine,
  { people, abort }: CheckContext,
): Promise<void> {
  const { page } = await people.owner.window(engine, { host: "desktop" })
  for (const [name, color] of [
    ["a white page", "#ffffff"],
    ["a black page", "#000000"],
  ] as const) {
    await page.evaluate(() =>
      window.localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
    )
    await page.reload()
    await installVisitedBrowser(page, color)
    await openVisitedPage(page)
    const where = `${engine}, ${name}`
    await page.evaluate(() =>
      (window as unknown as { __holdPicture: () => void }).__holdPicture(),
    )
    await page.locator(`${BAR} button.browser-address`).click()
    const waiting = await waitFor(
      () => measure(page),
      (each) => each.rows !== null && each.held,
      abort,
      `${where}: the suggestions to wait for the page's picture`,
    )
    assert.ok(waiting.surface && waiting.bar)
    assert.ok(
      waiting.surface.bottom <= waiting.bar.bottom,
      `${where}: the box stays in the bar while the page is still drawn: ${JSON.stringify(waiting)}`,
    )
    await page.evaluate(() =>
      (window as unknown as { __givePicture: () => void }).__givePicture(),
    )
    const open = await waitFor(
      () => measure(page),
      (each) => each.rows !== null && !each.held,
      abort,
      `${where}: the suggestions`,
    )
    const said = `${where}: ${JSON.stringify(open)}`
    console.log(said)
    const { surface, box, rows, bar } = open
    assert.ok(surface && box && rows && bar, said)
    assert.ok(
      surface.left <= box.left &&
        surface.right >= box.right &&
        surface.top <= box.top &&
        surface.top >= bar.top,
      `the box holds the whole address bar: ${said}`,
    )
    assert.ok(
      rows.top >= box.bottom && rows.top - box.bottom <= 4,
      `the suggestions follow the address: ${said}`,
    )
    assert.ok(Math.abs(surface.bottom - rows.bottom) < 1, said)
    for (const { left, right } of open.neighbours)
      assert.ok(
        right <= surface.left || left >= surface.right,
        `the box covers no button beside it: ${said}`,
      )
    assert.deepEqual(open.pageInks, [], `the app's inks on the box: ${said}`)
    for (const ink of [open.text, open.row])
      assert.ok(Math.abs(ink - open.ground) > 0.35, `ink reads on the box: ${said}`)
    assert.ok(Math.abs(open.textLeft - open.titleLeft) < 1, `one text edge: ${said}`)
    assert.equal(open.fieldOnTop, "INPUT", said)
    assert.deepEqual(
      open.shown,
      ["Back", "Forward"],
      `only these stay beside the box: ${said}`,
    )
    assert.ok(open.glyph, said)
    await page.mouse.click(open.glyph.left + 8, (open.glyph.top + open.glyph.bottom) / 2)
    assert.equal((await measure(page)).focused, "Web address", `${said}: the glyph`)
    await page.mouse.click(surface.left + 2, rows.bottom - 2)
    assert.equal((await measure(page)).focused, "Web address", `${said}: keeps the caret`)
    await page.keyboard.press("Escape")
    await page.locator(SURFACE).waitFor({ state: "detached" })
    await waitFor(
      () => measure(page),
      ({ shown }) =>
        shown.map((each) => each.replace(/ \(.*/, "")).join() === RESTS.join(),
      abort,
      `${where}: every button to be back once the address is left`,
    )

    await page.keyboard.press("Enter")
    await page.locator(SURFACE).waitFor()
    await page.keyboard.press("Tab")
    const tabbed = await waitFor(
      () => measure(page),
      (each) => each.surface === null,
      abort,
      `${where}: Tab to leave the address`,
    )
    assert.match(tabbed.focused, /^Bookmark this page/, `${where}: Tab goes on`)

    await page.locator(`${BAR} .workspace-browser-more`).click()
    await page.getByRole("menu").waitFor()
    await page.keyboard.press(`${await commandKey(page)}+l`)
    await page.getByRole("menu").waitFor({ state: "detached" })
    await waitFor(
      () => measure(page),
      (each) => each.surface !== null && each.focused === "Web address",
      abort,
      `${where}: the address key to close More and edit the address`,
    )
    await page.keyboard.press("Escape")
    await page.locator(SURFACE).waitFor({ state: "detached" })
  }
}
