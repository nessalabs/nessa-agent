#!/usr/bin/env node
/**
 * Issues: the third layout shows the chosen project's issues as a board,
 * draws a column of thousands without drawing every card, falls back to the
 * list where five columns do not fit, and opens an issue's peek and page.
 * No console or page error along the way.
 */
import { attempt } from "./lib/cli.mjs"
import { need, openPage, withEngines } from "./lib/browser.mjs"
import { main } from "./lib/run.mjs"
import { css, keys, names } from "./lib/selectors.mjs"

const meta = {
  name: "issues-board",
  summary: "Issues layout: board, virtual columns, list fallback, peek and page",
  defaults: { engine: "chromium,webkit", layout: "issues" },
  help: `
Usage: node verification/desktop/scripts/issues-board.mjs [options] [--shots <dir>]

Checks, per engine:
  board        the Issues layout draws five columns with their counts
  virtual      a column of thousands draws at most a screenful of cards
  peek         Enter on a card opens its peek, with the description read
  peek-escape  Escape closes the peek and focus is back on the card
  create       New issue opens a card in Todo
  move         Space, Left, Space moves that card to Backlog, and it settles there
  page         Open page shows the issue as a page; Back returns to the board
  settings     Settings › Workspace › Layout offers Issues third, chosen
  source       the project's settings change its issues to a GitHub repository,
               and the board stops offering New issue
  list         at 900px wide the board gives way to the list, which j/k move through
  console      no console.error / pageerror`,
}

const shots = (() => {
  const at = process.argv.indexOf("--shots")
  return at > 0 ? process.argv[at + 1] : undefined
})()

await main(meta, async ({ options, rep, url }) => {
  await withEngines(options, rep, async (engine, browser) => {
    const base = { engine, layout: "issues" }
    const seeded = new URL(url)
    let opened
    const loaded = await attempt(rep, { ...base, name: "board" }, async () => {
      opened = await openPage(browser, {
        url: seeded.href,
        layout: "issues",
        readySelector: ".issues-view",
      })
      const { page } = opened
      await need(page, ".issues-board", "the board")
      await page.waitForFunction(
        () => document.querySelectorAll(".issue-card").length > 0,
      )
      const heads = await page.locator(".issues-column-name").allTextContents()
      if (heads.join(",") !== "Backlog,Todo,Working,Review,Done")
        throw new Error(`columns are ${heads.join(",")}`)
      if (shots) await page.screenshot({ path: `${shots}/issues-board-${engine}.png` })
      return { columns: heads.length }
    })
    if (!loaded.ok) {
      await opened?.close()
      return
    }
    const { page } = opened
    await attempt(rep, { ...base, name: "virtual" }, async () => {
      const counts = await page.locator(".issues-column-count").allTextContents()
      const drawn = await page.locator(".issue-card").count()
      const total = counts.reduce((sum, n) => sum + Number(n), 0)
      if (total > 200 && drawn >= total)
        throw new Error(`drew ${drawn} of ${total} cards`)
      return { total, drawn }
    })
    await attempt(rep, { ...base, name: "peek" }, async () => {
      await page.locator(".issue-card").first().focus()
      await page.keyboard.press("Enter")
      await need(page, ".issues-peek .issue-detail", "the peek")
      await page.waitForFunction(
        () =>
          !document
            .querySelector(".issues-peek .issue-detail-description")
            ?.textContent?.includes("Reading"),
      )
      // In place: its right edge on the window's, its width the 420px it opens at.
      await page.waitForFunction(() => {
        const box = document.querySelector(".issues-peek")?.getBoundingClientRect()
        return (
          box && Math.abs(box.right - innerWidth) < 1 && Math.abs(box.width - 420) < 1
        )
      })
      if (shots) await page.screenshot({ path: `${shots}/issues-peek-${engine}.png` })
      return {}
    })
    const title = "Checked by the issues board script"
    await attempt(rep, { ...base, name: "peek-escape" }, async () => {
      await page.keyboard.press("Escape")
      await page.locator(".issues-peek").waitFor({ state: "detached" })
      // Focus goes back to the card the peek was opened from.
      const back = await page.evaluate(() =>
        document.activeElement?.classList.contains("issue-card"),
      )
      if (!back) throw new Error("focus did not return to the card after Escape")
      return {}
    })
    await attempt(rep, { ...base, name: "create" }, async () => {
      await page.getByRole("button", { name: "New issue", exact: true }).click()
      await page.getByRole("dialog").locator("textarea").fill(`${title}. More words.`)
      await page
        .getByRole("dialog")
        .getByRole("button", { name: "Open issue", exact: true })
        .click()
      const card = page.locator(".issue-card", { hasText: title })
      await card.waitFor()
      const status = await card.evaluate((each) =>
        each.closest("[data-status]")?.getAttribute("data-status"),
      )
      if (status !== "todo") throw new Error(`a new issue stood in ${status}`)
      return {}
    })
    await attempt(rep, { ...base, name: "move" }, async () => {
      const card = page.locator(".issue-card", { hasText: title })
      await card.focus()
      await page.keyboard.press("Space")
      await page.keyboard.press("ArrowLeft")
      await page.keyboard.press("Space")
      await page.waitForFunction((text) => {
        const found = [...document.querySelectorAll(".issue-card")].find((each) =>
          each.textContent?.includes(text),
        )
        return (
          found?.closest("[data-status]")?.getAttribute("data-status") === "backlog" &&
          !found.querySelector("[data-pending]")
        )
      }, title)
      await card.focus()
      await page.keyboard.press("Enter")
      await need(page, ".issues-peek .issue-detail", "the peek")
      return {}
    })
    await attempt(rep, { ...base, name: "page" }, async () => {
      await page.getByRole("button", { name: "Open page" }).click()
      await need(page, ".issues-page .issue-detail", "the issue page")
      if (shots) await page.screenshot({ path: `${shots}/issues-page-${engine}.png` })
      await page.locator(".issues-page-bar button").click()
      await need(page, ".issues-board", "the board again")
      return {}
    })
    await attempt(rep, { ...base, name: "settings" }, async () => {
      await page.keyboard.press(keys.settings)
      await page
        .locator(css.settingsCategory, { hasText: names.workspaceSettings })
        .click()
      await page.locator(css.settingsTab, { hasText: "Layout" }).click()
      const group = page.getByRole("radiogroup").first()
      const labels = (await group.getByRole("radio").allInnerTexts()).map((text) =>
        text.trim(),
      )
      if (labels.at(-1) !== "Issues")
        throw new Error(`layouts offered: ${labels.join(", ")}`)
      const chosen = await group.getByRole("radio", { checked: true }).innerText()
      if (chosen.trim() !== "Issues") throw new Error(`${chosen} is chosen, not Issues`)
      if (shots)
        await group.screenshot({ path: `${shots}/issues-settings-${engine}.png` })
      await page.getByRole("button", { name: "Back to nessa Studio" }).first().click()
      await page.waitForSelector(css.settings, { state: "detached" })
      return { labels }
    })
    await attempt(rep, { ...base, name: "source" }, async () => {
      // The chosen project's settings: General › Issues, changed to a repository.
      const project = await page.locator(".issues-view").getAttribute("data-project")
      const open = page.locator(`[data-channel-settings-open="${project}"]`)
      await open.hover({ force: true })
      await open.click({ force: true })
      const dialog = page.locator("[data-channel-settings]")
      await dialog.locator('[data-channel-settings-tab="general"]').click()
      const setting = dialog.locator("[data-channel-issues]")
      await page.waitForFunction(
        () =>
          document
            .querySelector("[data-channel-issues]")
            ?.getAttribute("data-issue-source") === "nessa",
      )
      await setting.locator("[data-choice-trigger]").click()
      await page
        .getByRole("menuitemradio", { name: "GitHub · nessalabs/gateway" })
        .click()
      await page.waitForFunction(
        () =>
          document
            .querySelector("[data-channel-issues]")
            ?.getAttribute("data-issue-source") === "github",
      )
      if (shots) await dialog.screenshot({ path: `${shots}/issues-source-${engine}.png` })
      await dialog.getByRole("button", { name: "Close" }).click()
      await page.locator("[data-channel-settings]").waitFor({ state: "hidden" })
      // A GitHub project opens its issues on GitHub: the board offers no New issue.
      await page.waitForFunction(
        () =>
          ![...document.querySelectorAll(".issues-header button")].some(
            (button) => button.textContent?.trim() === "New issue",
          ),
      )
      return {}
    })
    await attempt(rep, { ...base, name: "list" }, async () => {
      await page.setViewportSize({ width: 900, height: 800 })
      await need(page, ".issues-list", "the list")
      await page.locator(".issues-list").focus()
      await page.keyboard.press("j")
      await page.keyboard.press("j")
      const active = await page.locator(".issues-list-row[data-active]").count()
      if (active !== 1) throw new Error(`${active} rows active after j j`)
      if (shots) await page.screenshot({ path: `${shots}/issues-list-${engine}.png` })
      return {}
    })
    await attempt(rep, { ...base, name: "console" }, async () => {
      if (opened.heldErrorCount > 0)
        throw new Error(`${opened.heldErrorCount} page errors`)
      return {}
    })
    await opened.close()
  })
})
