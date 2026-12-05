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

const rowGeometry = (page) =>
  page.evaluate(() => {
    const middle = (box) => box.top + box.height / 2
    const failures = []
    const rows = [...document.querySelectorAll(".teams-item, .teams-row")]
    for (const row of rows) {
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
        ]) {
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
          if (side.scrollWidth > side.clientWidth + 1)
            failures.push(`${label}: side overflows`)
        }
      }
    }
    return { failures, rows: rows.length }
  })

const headGeometry = (page, longName) =>
  page.evaluate((longName) => {
    const middle = (box) => box.top + box.height / 2
    const failures = []
    const head = document.querySelector(".teams-head")
    const title = document.querySelector(".teams-title")
    const actions = document.querySelector('button[aria-label="Team actions"]')
    if (!head || !title || !actions) return { failures: ["no team head"] }
    if (longName) title.textContent = longName
    const headBox = head.getBoundingClientRect()
    const titleBox = title.getBoundingClientRect()
    const actionsBox = actions.getBoundingClientRect()
    const line = parseFloat(getComputedStyle(title).lineHeight) || titleBox.height
    if (titleBox.height > line * 1.5)
      failures.push(`title takes ${titleBox.height}px, more than one line`)
    for (const step of document.querySelectorAll(
      ".teams-crumb button, .teams-crumb svg",
    )) {
      const at = step.getBoundingClientRect()
      if (Math.abs(middle(at) - middle(titleBox)) > 1.5)
        failures.push(`crumb part centre ${middle(at)} vs title ${middle(titleBox)}`)
    }
    if (Math.abs(middle(actionsBox) - middle(titleBox)) > 1.5)
      failures.push(`⋯ centre ${middle(actionsBox)} vs title ${middle(titleBox)}`)
    if (titleBox.right > actionsBox.left + 0.5)
      failures.push(`title runs to ${titleBox.right}, under ⋯ at ${actionsBox.left}`)
    if (actionsBox.right > headBox.right + 0.5)
      failures.push(`⋯ ends at ${actionsBox.right}, past the head's ${headBox.right}`)
    if (longName && title.scrollWidth <= title.clientWidth)
      failures.push("a long title does not truncate")
    return {
      failures,
      measured: {
        title: titleBox.height,
        line,
        truncated: title.scrollWidth > title.clientWidth,
      },
    }
  }, longName)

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

      await attempt(rep, { engine, name: "layout" }, async () => {
        const failures = []
        const measured = {}
        for (const query of ["view=list", "view=team&team=design"]) {
          const { page, close } = await open(query)
          try {
            const rows = await rowGeometry(page)
            failures.push(...rows.failures.map((each) => `${query}: ${each}`))
            measured[query] = { rows: rows.rows }
            if (query.startsWith("view=team")) {
              const head = await headGeometry(page, null)
              failures.push(...head.failures.map((each) => `${query} head: ${each}`))
              const long = await headGeometry(
                page,
                "A team with a name far too long to fit on one line of the header",
              )
              failures.push(...long.failures.map((each) => `${query} long head: ${each}`))
              measured[query].head = head.measured
              measured[query].longHead = long.measured
            }
          } finally {
            await close().catch(() => {})
          }
        }
        return { failures, measured }
      })

      await attempt(rep, { engine, name: "person-actions-on-hover" }, async () => {
        const { page, close } = await open("view=team&team=design")
        try {
          const actions = page.getByRole("button", { name: "Actions for Mira" })
          const row = page.locator(".teams-item", { has: actions })
          const opacity = () =>
            actions.evaluate(async (element) => {
              await Promise.all(element.getAnimations().map((a) => a.finished))
              return Number(getComputedStyle(element).opacity)
            })
          await page.mouse.move(0, 0)
          const rest = await opacity()
          await row.hover()
          const hovered = await opacity()
          await page.mouse.move(0, 0)
          await actions.focus()
          const focused = await opacity()
          const failures = []
          if (rest !== 0) failures.push(`at rest ⋯ has opacity ${rest}`)
          if (hovered !== 1)
            failures.push(`with the row hovered ⋯ has opacity ${hovered}`)
          if (focused !== 1) failures.push(`with ⋯ focused it has opacity ${focused}`)
          return { failures, measured: { rest, hovered, focused } }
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
