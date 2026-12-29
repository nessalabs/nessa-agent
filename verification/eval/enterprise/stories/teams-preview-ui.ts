import assert from "node:assert/strict"
import type { Browser, Page } from "playwright"
import { gateway, story, waitFor } from "../../src/index.ts"
import { startPreviewServer } from "../preview-server.ts"

const TEAMS_PAGE = "/teams-preview.html"
const READY = ".teams-list, .teams-page, .teams-access, .teams-choices"
const ROW = ".teams-card[role=list] > [role=listitem]"
const ROW_MAIN = ".teams-row-main"
const ACTIONS = 'button[aria-label="Group actions"]'
const RENAME = 'input[aria-label="Group name"]'
const PERSON_NAME = 'input[aria-label="Person\'s name"]'
const DIALOG = "[role=dialog]"
const RADIO = "[role=radio]"

const focused = (page: Page) =>
  page.evaluate(() => ({
    label: document.activeElement?.getAttribute("aria-label") ?? null,
    tag: document.activeElement?.tagName ?? null,
    text: document.activeElement?.textContent?.trim() ?? null,
  }))

const rowGeometry = (page: Page) =>
  page.evaluate(() => {
    const middle = (box: DOMRect) => box.top + box.height / 2
    const failures: string[] = []
    const rows = Array.from(document.querySelectorAll(".teams-item, .teams-row"))
    let tiled = 0
    for (const row of rows) {
      const tile = row.querySelector(":scope > .mark-tile")
      const text = row.querySelector(".teams-row-text")
      if (tile && text) {
        tiled += 1
        const label = row.querySelector(".teams-row-name")?.textContent?.trim() ?? ""
        const block = middle(text.getBoundingClientRect())
        for (const [what, part] of [
          ["tile", tile],
          ["side", row.querySelector(".teams-row-side")],
        ] as const) {
          if (!part) continue
          const at = middle(part.getBoundingClientRect())
          if (Math.abs(at - block) > 1)
            failures.push(`${label}: ${what} centre ${at} vs text block ${block}`)
        }
      }
      const name = row.querySelector(".teams-row-name")
      if (!name) continue
      const label = name.textContent?.trim() ?? ""
      const box = row.getBoundingClientRect()
      const named = name.getBoundingClientRect()
      const line = parseFloat(getComputedStyle(name).lineHeight) || named.height
      if (named.height > line * 1.5)
        failures.push(`${label}: name takes ${named.height}px, more than one line`)
      if (row.querySelector(".teams-row-detail") === null) {
        const lead = row.querySelector(".teams-mark, .teams-person")
        const side = row.querySelector(".teams-row-side")
        for (const [what, part] of [
          ["mark", lead],
          ["side", side],
        ] as const) {
          if (!part) continue
          const at = part.getBoundingClientRect()
          if (Math.abs(middle(at) - middle(named)) > 1.5)
            failures.push(
              `${label}: ${what} centre ${middle(at)} vs name ${middle(named)}`,
            )
        }
        if (side) {
          const at = side.getBoundingClientRect()
          if (at.right > box.right + 0.5)
            failures.push(
              `${label}: side ends at ${at.right}, past the row's ${box.right}`,
            )
          if (named.right > at.left + 0.5)
            failures.push(
              `${label}: name runs to ${named.right}, under the side at ${at.left}`,
            )
          const text = document.createRange()
          text.selectNodeContents(name)
          const textEnd = Math.min(text.getBoundingClientRect().right, named.right)
          for (const part of Array.from(side.querySelectorAll("*"))) {
            const inner = part.getBoundingClientRect()
            if (inner.width === 0) continue
            if (inner.left < textEnd - 0.5 || inner.right > box.right + 0.5)
              failures.push(
                `${label}: side part at ${inner.left} to ${inner.right} leaves ${textEnd} to ${box.right}`,
              )
          }
        }
      }
    }
    return { failures, rows: rows.length, tiled }
  })

const headGeometry = (page: Page, longName: string | null) =>
  page.evaluate((override) => {
    const middle = (box: DOMRect) => box.top + box.height / 2
    const failures: string[] = []
    const head = document.querySelector(".teams-head")
    const title = document.querySelector(".teams-title")
    const actions = document.querySelector('button[aria-label="Group actions"]')
    if (!head || !title || !actions) return { failures: ["no team head"] }
    if (override) title.textContent = override
    const headBox = head.getBoundingClientRect()
    const titleBox = title.getBoundingClientRect()
    const actionsBox = actions.getBoundingClientRect()
    const line = parseFloat(getComputedStyle(title).lineHeight) || titleBox.height
    if (titleBox.height > line * 1.5)
      failures.push(`title takes ${titleBox.height}px, more than one line`)
    for (const step of Array.from(
      document.querySelectorAll(".teams-crumb button, .teams-crumb svg"),
    )) {
      const at = step.getBoundingClientRect()
      if (Math.abs(middle(at) - middle(titleBox)) > 1.5)
        failures.push(`crumb part centre ${middle(at)} vs title ${middle(titleBox)}`)
    }
    if (Math.abs(middle(actionsBox) - middle(titleBox)) > 1.5)
      failures.push(`actions centre ${middle(actionsBox)} vs title ${middle(titleBox)}`)
    if (titleBox.right > actionsBox.left + 0.5)
      failures.push(
        `title runs to ${titleBox.right}, under actions at ${actionsBox.left}`,
      )
    if (actionsBox.right > headBox.right + 0.5)
      failures.push(`actions ends at ${actionsBox.right}, past head ${headBox.right}`)
    if (override && title.scrollWidth <= title.clientWidth)
      failures.push("a long title does not truncate")
    return { failures }
  }, longName)

async function openMenuItem(page: Page, name: string) {
  await page.locator(ACTIONS).click()
  await page.getByRole("menuitem", { name }).click()
}

async function withPreviewPage(
  browser: Browser,
  baseUrl: string,
  query: string,
  abort: AbortSignal,
  body: (page: Page) => Promise<void>,
) {
  const context = await browser.newContext({ viewport: { width: 760, height: 800 } })
  try {
    const page = await context.newPage()
    const pageErrors: string[] = []
    page.on("pageerror", (error) => pageErrors.push(error.message))
    await page.goto(new URL(`${TEAMS_PAGE}?${query}`, baseUrl).href, {
      timeout: 60_000,
    })
    await waitFor(
      async () => (await page.locator(READY).count()) > 0,
      (ready) => ready,
      AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
      `teams preview (${query}) ready`,
    )
    await body(page)
    assert.deepEqual(pageErrors, [], `no uncaught page errors in ${query}`)
  } finally {
    await context.close()
  }
}

export default story(
  {
    rule: "GROUP-010",
    scenario: "teams-preview-layout-focus-and-delete",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  async ({ people, abort }) => {
    const preview = await startPreviewServer(abort)
    try {
      const baseWindow = await people.owner.window()
      try {
        const browser = baseWindow.page.context().browser()
        assert.ok(browser, "browser handle available")

        await withPreviewPage(browser, preview.url, "view=list", abort, async (page) => {
          const row = page.locator(ROW).nth(2)
          await row.locator(ROW_MAIN).hover()
          await row.evaluate((element) =>
            Promise.all(element.getAnimations().map((animation) => animation.finished)),
          )
          const measured = await row.evaluate((element) => {
            const card = element.parentElement!.getBoundingClientRect()
            const box = element.getBoundingClientRect()
            return {
              rowLeft: box.left,
              rowRight: box.right,
              cardLeft: card.left,
              cardRight: card.right,
              background: getComputedStyle(element).backgroundColor,
            }
          })
          assert.ok(Math.abs(measured.rowLeft - measured.cardLeft) <= 1)
          assert.ok(Math.abs(measured.rowRight - measured.cardRight) <= 1)
          assert.equal(/rgba\(0, 0, 0, 0\)|transparent/.test(measured.background), false)
        })

        for (const query of ["view=list", "view=team&team=design"]) {
          await withPreviewPage(browser, preview.url, query, abort, async (page) => {
            const rows = await rowGeometry(page)
            assert.deepEqual(rows.failures, [], `${query} row geometry`)
            if (query.startsWith("view=team")) {
              assert.equal(rows.tiled, 2, "Model keys rows lead with a tile")
              assert.deepEqual((await headGeometry(page, null)).failures, [])
              assert.deepEqual(
                (
                  await headGeometry(
                    page,
                    "A team with a name far too long to fit on one line of the header",
                  )
                ).failures,
                [],
              )
            }
          })
        }

        await withPreviewPage(
          browser,
          preview.url,
          "view=team&team=design",
          abort,
          async (page) => {
            const actions = page.getByRole("button", { name: "Actions for Mira" })
            const row = page.locator(".teams-item", { has: actions })
            const opacity = () =>
              actions.evaluate(async (element) => {
                await Promise.all(
                  element.getAnimations().map((animation) => animation.finished),
                )
                return Number(getComputedStyle(element).opacity)
              })
            await page.mouse.move(0, 0)
            assert.equal(await opacity(), 0)
            await row.hover()
            assert.equal(await opacity(), 1)
            await page.mouse.move(0, 0)
            await actions.focus()
            assert.equal(await opacity(), 1)
          },
        )

        await withPreviewPage(
          browser,
          preview.url,
          "view=team&team=product-design",
          abort,
          async (page) => {
            await openMenuItem(page, "Rename")
            await page.keyboard.press("ControlOrMeta+A")
            await page.keyboard.type("Quick")
            assert.equal(await page.locator(RENAME).inputValue(), "Quick")
            assert.equal((await focused(page)).label, "Group name")
            await page.keyboard.press("Enter")
            await waitFor(
              async () => (await page.locator(RENAME).count()) === 0,
              (detached) => detached,
              AbortSignal.any([abort, AbortSignal.timeout(5_000)]),
              "team rename input detached",
            )
            await waitFor(
              async () => (await focused(page)).label === "Group actions",
              (returned) => returned,
              AbortSignal.any([abort, AbortSignal.timeout(5_000)]),
              "focus returned to Group actions",
            )
            assert.equal((await focused(page)).label, "Group actions")
          },
        )

        await withPreviewPage(
          browser,
          preview.url,
          "view=team&team=product-design",
          abort,
          async (page) => {
            await page.getByRole("button", { name: "Actions for Mira" }).click()
            await page.getByRole("menuitem", { name: "Rename" }).click()
            await waitFor(
              async () => (await page.locator(PERSON_NAME).count()) > 0,
              (present) => present,
              AbortSignal.any([abort, AbortSignal.timeout(5_000)]),
              "person rename input present",
            )
            await waitFor(
              async () => (await focused(page)).label === "Person's name",
              (isFocused) => isFocused,
              AbortSignal.any([abort, AbortSignal.timeout(2_000)]),
              "person rename input focused",
            )
            assert.equal((await focused(page)).label, "Person's name")
            await page.keyboard.press("ControlOrMeta+A")
            await page.keyboard.type("Mira Okafor")
            assert.equal(await page.locator(PERSON_NAME).inputValue(), "Mira Okafor")
            await page.keyboard.press("Enter")
            await waitFor(
              async () => (await page.locator(PERSON_NAME).count()) === 0,
              (detached) => detached,
              AbortSignal.any([abort, AbortSignal.timeout(5_000)]),
              "person rename input detached",
            )
            await waitFor(
              async () =>
                (await focused(page)).label?.startsWith("Actions for Mira") ?? false,
              (returned) => returned,
              AbortSignal.any([abort, AbortSignal.timeout(5_000)]),
              "focus returned to Actions for Mira",
            )
            assert.ok((await focused(page)).label?.startsWith("Actions for Mira"))
          },
        )

        await withPreviewPage(
          browser,
          preview.url,
          "view=team&team=product-design",
          abort,
          async (page) => {
            await openMenuItem(page, "Move into another group…")
            const radios = page.locator(`${DIALOG} ${RADIO}`)
            await waitFor(
              async () => (await radios.count()) > 0,
              (present) => present,
              AbortSignal.any([abort, AbortSignal.timeout(5_000)]),
              "move dialog radios present",
            )
            const stops = await radios.evaluateAll(
              (all) =>
                all.filter((radio) => (radio as HTMLElement).tabIndex === 0).length,
            )
            assert.equal(stops, 1)
            await page.locator(`${DIALOG} ${RADIO}[tabindex="0"]`).focus()
            const before = (await focused(page)).text
            await page.keyboard.press("ArrowDown")
            const moved = await focused(page)
            assert.notEqual(moved.text, before)
            assert.equal(
              await page.evaluate(
                () => document.activeElement?.getAttribute("aria-checked") ?? null,
              ),
              "true",
            )
            await page.keyboard.press("Escape")
            await waitFor(
              async () => (await page.locator(DIALOG).count()) === 0,
              (detached) => detached,
              AbortSignal.any([abort, AbortSignal.timeout(5_000)]),
              "move dialog detached",
            )
            await waitFor(
              async () => (await focused(page)).label === "Group actions",
              (returned) => returned,
              AbortSignal.any([abort, AbortSignal.timeout(5_000)]),
              "focus returned to Group actions after move dialog close",
            )
            assert.equal((await focused(page)).label, "Group actions")
          },
        )

        await withPreviewPage(
          browser,
          preview.url,
          "view=team&team=design",
          abort,
          async (page) => {
            await openMenuItem(page, "Delete group…")
            const dialog = page.locator(DIALOG)
            const asked = await dialog.innerText()
            assert.match(asked, /Delete Design\?/)
            await dialog.getByRole("button", { name: "Delete group" }).click()
            await waitFor(
              async () => (await page.getByText("Design still owns work").count()) > 0,
              (shown) => shown,
              AbortSignal.any([abort, AbortSignal.timeout(5_000)]),
              "delete refusal text visible",
            )
            const blocked = await dialog.innerText()
            assert.ok(blocked.includes("Atlas site"))
            assert.ok(blocked.includes("Icon set"))
          },
        )
      } finally {
        await baseWindow.close()
      }
    } finally {
      await preview.close()
    }
  },
)
