import assert from "node:assert/strict"
import type { Page } from "playwright"
import { waitFor, type CheckContext } from "../src/index.ts"

type Engine = "chromium" | "webkit"

interface Clearance {
  readonly actionsRight: number | null
  readonly titlebarLeft: number | null
  readonly actionsMiddle: number | null
  readonly addMiddle: number | null
  readonly bandMiddle: number | null
  readonly cornerGaps: readonly [number, number] | null
}

const TOOLBAR =
  ".project-page[data-stripless] .project-browser .workspace-browser-toolbar"

async function clearance(page: Page): Promise<Clearance> {
  return page.evaluate((toolbar) => {
    const actions = document
      .querySelector(`${toolbar} .workspace-browser-actions`)
      ?.getBoundingClientRect()
    const button = document
      .querySelector(`${toolbar} .workspace-browser-actions button`)
      ?.getBoundingClientRect()
    const add = document
      .querySelector(".workspace-titlebar-extra .issues-add")
      ?.getBoundingClientRect()
    const bar = document.querySelector(toolbar)
    const band = bar?.getBoundingClientRect()
    const rule = bar ? parseFloat(getComputedStyle(bar).borderBottomWidth) || 0 : 0
    const card = document
      .querySelector(".project-page[data-stripless] > .project-tab-body")
      ?.getBoundingClientRect()
    const titlebar = Array.from(
      document.querySelectorAll(
        ".workspace-titlebar-extra, .workspace-titlebar-trailing",
      ),
    ).map((each) => each.getBoundingClientRect())
    return {
      actionsRight: actions && actions.width > 0 ? actions.right : null,
      titlebarLeft: titlebar.length
        ? Math.min(...titlebar.map((each) => each.left))
        : null,
      actionsMiddle: button ? (button.top + button.bottom) / 2 : null,
      addMiddle: add ? (add.top + add.bottom) / 2 : null,
      cornerGaps:
        card && add
          ? ([add.top - (card.top + 1), card.right - 1 - add.right] as const)
          : null,
      bandMiddle: band ? (band.top + band.bottom - rule) / 2 : null,
    }
  }, TOOLBAR)
}

export async function titlebarAddClearance(
  engine: Engine,
  { people, abort }: CheckContext,
): Promise<void> {
  const opened = await people.owner.window(engine, { host: "desktop" })
  const { page } = opened
  await page.evaluate(() =>
    window.localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
  )
  await page.reload()
  await page.locator(".issues-side .issues-side-new").click()
  const field = page.locator(".project-new-tab-field input")
  await field.waitFor()
  await field.fill("example.com")
  await page.keyboard.press("Enter")
  const toolbar = page.locator(TOOLBAR)
  await waitFor(
    () => toolbar.count(),
    (count) => count === 1,
    abort,
    `${engine}: the General space's one browser tab to show its toolbar with no tab strip`,
  )

  const viewport = page.viewportSize()
  assert.ok(viewport, "page has a viewport size")
  try {
    for (const width of [viewport.width, 900]) {
      await page.setViewportSize({ width, height: viewport.height })
      await toolbar.hover()
      const measured: Clearance = await waitFor(
        () => clearance(page),
        (each) => each.actionsRight !== null && each.titlebarLeft !== null,
        abort,
        `${engine}: browser actions and titlebar controls to lay out at ${width}px`,
      )
      assert.ok(
        measured.actionsRight !== null &&
          measured.titlebarLeft !== null &&
          measured.actionsRight <= measured.titlebarLeft,
        `${engine} at ${width}px: the browser's Downloads and Private browsing end before the titlebar's Add ` +
          `(actions right ${measured.actionsRight}, titlebar left ${measured.titlebarLeft})`,
      )
      assert.ok(
        measured.actionsMiddle !== null &&
          measured.addMiddle !== null &&
          Math.abs(measured.actionsMiddle - measured.addMiddle) <= 0.5,
        `${engine} at ${width}px: the browser's buttons sit on the titlebar Add's line ` +
          `(buttons middle ${measured.actionsMiddle}, Add middle ${measured.addMiddle})`,
      )
      assert.ok(
        measured.bandMiddle !== null &&
          measured.addMiddle !== null &&
          Math.abs(measured.bandMiddle - measured.addMiddle) <= 0.5,
        `${engine} at ${width}px: the titlebar's Add sits in the middle of the toolbar band ` +
          `(band middle ${measured.bandMiddle}, Add middle ${measured.addMiddle})`,
      )
      assert.ok(
        measured.cornerGaps !== null &&
          Math.abs(measured.cornerGaps[0] - measured.cornerGaps[1]) <= 0.5,
        `${engine} at ${width}px: the titlebar's Add sits as far from the card's top edge as from its right edge ` +
          `(gaps ${measured.cornerGaps?.join(", ")})`,
      )
    }
  } finally {
    await page.setViewportSize(viewport)
  }
}

async function shownAt(page: Page) {
  return page.evaluate((toolbar) => {
    const opacity = (label: string) => {
      const found = document.querySelector(`${toolbar} button[aria-label="${label}"]`)
      return found ? getComputedStyle(found).opacity : ""
    }
    const box = (selector: string) =>
      document.querySelector(`${toolbar} ${selector}`)?.getBoundingClientRect()
    const shade = box(".browser-address-box")
    const actions = box(".workspace-browser-actions")
    const text = box(".browser-address")
    const title = document.querySelector(`${toolbar} .browser-address-rest`)
    return {
      reload: opacity("Reload"),
      back: opacity("Back"),
      downloads: opacity("Downloads"),
      private: opacity("Private browsing"),
      inside:
        !!shade &&
        !!actions &&
        actions.left >= shade.left &&
        actions.right <= shade.right + 0.5,
      clear: !!text && !!actions && text.right <= actions.left + 0.5,
      cut: !!title && title.scrollWidth > title.clientWidth,
      titleRight: title?.getBoundingClientRect().right ?? 0,
      actionsLeft: actions?.left ?? 0,
    }
  }, TOOLBAR)
}

export async function toolbarRestsQuietly(
  engine: Engine,
  { people, abort }: CheckContext,
): Promise<void> {
  const opened = await people.owner.window(engine, { host: "desktop" })
  const { page } = opened
  await page.evaluate(() =>
    window.localStorage.setItem("nessa.desktop.workspace-layout", "issues"),
  )
  await page.reload()
  await page.evaluate(() => {
    const win = window as unknown as Record<string, unknown>
    let url = ""
    win.__fakeBrowser = (_key: string, action: { kind: string; url?: string }) => {
      if (action.kind === "show" || action.kind === "navigate") url = action.url ?? url
      if (action.kind === "close" || action.kind === "place") return Promise.resolve(null)
      return Promise.resolve({
        url,
        favicon: null,
        faviconSettled: true,
        title: "A very long page title ".repeat(12).trim(),
        color: null,
        audible: false,
        snapshot: null,
        canGoBack: false,
        canGoForward: false,
      })
    }
  })
  await page.locator(".issues-side .issues-side-new").click()
  const field = page.locator(".project-new-tab-field input")
  await field.waitFor()
  await field.fill("long.test")
  await page.keyboard.press("Enter")
  const toolbar = page.locator(TOOLBAR)
  await toolbar.locator(".browser-address-rest").waitFor()
  await page.mouse.move(640, 500)
  const rest = await waitFor(
    () => shownAt(page),
    (each) => each.downloads === "0" && each.reload === "0.6" && each.cut,
    abort,
    `${engine}: the header to rest with Reload dimmed and its long title cut short`,
  )
  assert.equal(rest.back, "0.25", `${engine}: Back is faint while it has nowhere to go`)
  assert.equal(rest.private, "0", `${engine}: Private browsing waits for the pointer`)
  await toolbar.hover()
  const hovered = await waitFor(
    () => shownAt(page),
    (each) => each.downloads === "1" && each.private === "1" && each.reload === "1",
    abort,
    `${engine}: every control to show under the pointer`,
  )
  assert.ok(
    hovered.inside,
    `${engine}: Downloads and Private browsing sit in the address box`,
  )
  assert.ok(
    hovered.clear && hovered.titleRight <= hovered.actionsLeft,
    `${engine}: a long title ends before Downloads (${hovered.titleRight}, ${hovered.actionsLeft})`,
  )
  await page.mouse.move(640, 500)
  await waitFor(
    () => shownAt(page),
    (each) => each.downloads === "0",
    abort,
    `${engine}: the header to go quiet again`,
  )
  await page.keyboard.press("Tab")
  await toolbar.getByRole("button", { name: "Downloads" }).focus()
  await waitFor(
    () => shownAt(page),
    (each) => each.downloads === "1" && each.private === "1",
    abort,
    `${engine}: the keyboard to bring the controls back`,
  )
}
