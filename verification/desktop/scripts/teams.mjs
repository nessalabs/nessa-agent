#!/usr/bin/env node
import { attempt, CannotRun } from "./lib/cli.mjs"
import { openPage, withEngines } from "./lib/browser.mjs"
import { main } from "./lib/run.mjs"
import { teamsPreview as t } from "./lib/selectors.mjs"

const at = (url, query) => new URL(`${t.page}?${query}`, url).href

const focused = (page) =>
  page.evaluate(() => ({
    label: document.activeElement?.getAttribute("aria-label") ?? null,
    tag: document.activeElement?.tagName ?? null,
    text: document.activeElement?.textContent?.trim() ?? null,
  }))

const openMenuItem = async (page, name) => {
  await page.locator(t.actions).click()
  await page.getByRole("menuitem", { name }).click()
}

await main(
  {
    name: "teams",
    summary: "teams tree, team page menu, pickers and delete refusal on the preview page",
    defaults: { engine: "chromium,webkit" },
  },
  async ({ options, rep, url, mode }) => {
    if (mode === "prod" && !options.given("url"))
      throw new CannotRun("the teams preview is served by the dev server only")
    await withEngines(options, rep, async (engine, browser) => {
      const open = (query) =>
        openPage(browser, {
          url: at(url, query),
          readySelector: t.ready,
          width: 760,
          height: 800,
        })

      await attempt(rep, { engine, name: "row-hover" }, async () => {
        const { page, close } = await open("view=list")
        try {
          const row = page.locator(t.row).nth(2)
          await row.locator(t.rowMain).hover()
          await row.evaluate((element) =>
            Promise.all(element.getAnimations().map((a) => a.finished)),
          )
          const measured = await row.evaluate((element) => {
            const card = element.parentElement.getBoundingClientRect()
            const box = element.getBoundingClientRect()
            return {
              rowLeft: box.left,
              rowRight: box.right,
              cardLeft: card.left,
              cardRight: card.right,
              background: getComputedStyle(element).backgroundColor,
            }
          })
          const failures = []
          if (
            Math.abs(measured.rowLeft - measured.cardLeft) > 1 ||
            Math.abs(measured.rowRight - measured.cardRight) > 1
          )
            failures.push(
              `hovered row spans ${measured.rowLeft}-${measured.rowRight}, card ${measured.cardLeft}-${measured.cardRight}`,
            )
          if (/rgba\(0, 0, 0, 0\)|transparent/.test(measured.background))
            failures.push("hovered row draws no hover")
          return { failures, measured }
        } finally {
          await close().catch(() => {})
        }
      })

      await attempt(rep, { engine, name: "rename-focus" }, async () => {
        const { page, close } = await open("view=team&team=product-design")
        try {
          await openMenuItem(page, "Rename")
          await page.keyboard.press(
            process.platform === "darwin" ? "Meta+A" : "Control+A",
          )
          await page.keyboard.type("Quick")
          const typed = await page.locator(t.rename).inputValue()
          const during = await focused(page)
          await page.keyboard.press("Enter")
          await page.locator(t.rename).waitFor({ state: "detached" })
          await page
            .waitForFunction(
              (selector) => document.activeElement?.matches(selector) ?? false,
              t.actions,
              { timeout: 5000 },
            )
            .catch(() => {})
          const after = await focused(page)
          const failures = []
          if (typed !== "Quick")
            failures.push(`typed at once, the field holds ${JSON.stringify(typed)}`)
          if (during.label !== "Team name")
            failures.push(`while renaming, focus is on ${JSON.stringify(during)}`)
          if (after.label !== "Team actions")
            failures.push(`after the rename, focus is on ${JSON.stringify(after)}`)
          return {
            failures,
            measured: { typed, during: during.label, after: after.label },
          }
        } finally {
          await close().catch(() => {})
        }
      })

      await attempt(rep, { engine, name: "person-rename-focus" }, async () => {
        const { page, close } = await open("view=team&team=product-design")
        try {
          await page.getByRole("button", { name: "Actions for Mira" }).click()
          await page.getByRole("menuitem", { name: "Rename" }).click()
          await page.locator(t.personName).waitFor()
          await page
            .waitForFunction(
              (selector) => document.activeElement?.matches(selector) ?? false,
              t.personName,
              { timeout: 2000 },
            )
            .catch(() => {})
          const during = await focused(page)
          await page.keyboard.press(
            process.platform === "darwin" ? "Meta+A" : "Control+A",
          )
          await page.keyboard.type("Mira Okafor")
          const typed = await page.locator(t.personName).inputValue()
          await page.keyboard.press("Enter")
          await page.locator(t.personName).waitFor({ state: "detached" })
          await page
            .waitForFunction(
              () =>
                document.activeElement
                  ?.getAttribute("aria-label")
                  ?.startsWith("Actions for Mira") ?? false,
              undefined,
              { timeout: 5000 },
            )
            .catch(() => {})
          const after = await focused(page)
          const failures = []
          if (during.label !== "Person's name")
            failures.push(`as the menu closes, focus is on ${JSON.stringify(during)}`)
          if (typed !== "Mira Okafor")
            failures.push(
              `typed through the keyboard, the field holds ${JSON.stringify(typed)}`,
            )
          if (!after.label?.startsWith("Actions for Mira"))
            failures.push(`after the rename, focus is on ${JSON.stringify(after)}`)
          return {
            failures,
            measured: { during: during.label, typed, after: after.label },
          }
        } finally {
          await close().catch(() => {})
        }
      })

      await attempt(rep, { engine, name: "move-keys" }, async () => {
        const { page, close } = await open("view=team&team=product-design")
        try {
          await openMenuItem(page, "Move into another team…")
          const radios = page.locator(`${t.dialog} ${t.radio}`)
          await radios.first().waitFor()
          const stops = await radios.evaluateAll(
            (all) => all.filter((r) => r.tabIndex === 0).length,
          )
          await page.locator(`${t.dialog} ${t.radio}[tabindex="0"]`).focus()
          const before = (await focused(page)).text
          await page.keyboard.press("ArrowDown")
          const moved = await focused(page)
          const checked = await page.evaluate(
            () => document.activeElement?.getAttribute("aria-checked") ?? null,
          )
          await page.keyboard.press("Escape")
          await page.locator(t.dialog).waitFor({ state: "detached" })
          await page
            .waitForFunction(
              (selector) => document.activeElement?.matches(selector) ?? false,
              t.actions,
              { timeout: 5000 },
            )
            .catch(() => {})
          const after = await focused(page)
          const failures = []
          if (stops !== 1) failures.push(`${stops} tab stops in the radio group`)
          if (moved.text === before) failures.push("ArrowDown did not move focus")
          if (checked !== "true")
            failures.push(`focus on ${moved.text} is not the checked choice`)
          if (after.label !== "Team actions")
            failures.push(`after closing, focus is on ${JSON.stringify(after)}`)
          return {
            failures,
            measured: { stops, before, moved: moved.text, after: after.label },
          }
        } finally {
          await close().catch(() => {})
        }
      })

      await attempt(rep, { engine, name: "delete-refused" }, async () => {
        const { page, close } = await open("view=team&team=design")
        try {
          await openMenuItem(page, "Delete team…")
          const dialog = page.locator(t.dialog)
          const asked = await dialog.innerText()
          await dialog.getByRole("button", { name: "Delete" }).click()
          await page.getByText("Design still owns work").waitFor({ timeout: 5000 })
          const blocked = await dialog.innerText()
          const failures = []
          if (!/Delete Design\?/.test(asked))
            failures.push(`first asks ${JSON.stringify(asked.slice(0, 60))}`)
          if (!blocked.includes("Atlas site") || !blocked.includes("Icon set"))
            failures.push("the refusal does not list the work Design owns")
          return {
            failures,
            measured: { asked: asked.split("\n")[0], blocked: blocked.split("\n")[0] },
          }
        } finally {
          await close().catch(() => {})
        }
      })
    })
  },
)
