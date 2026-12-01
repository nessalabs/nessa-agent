#!/usr/bin/env node
import { attempt } from "./lib/cli.mjs"
import { need, openPage, withEngines } from "./lib/browser.mjs"
import { main } from "./lib/run.mjs"
import { css, keys, names } from "./lib/selectors.mjs"

const meta = {
  name: "issues-board",
  summary: "Issues layout: list, new issue, peek, page, board and list fallback",
  defaults: { engine: "chromium,webkit", layout: "issues" },
  help: `
Usage: node verification/desktop/scripts/issues-board.mjs [options] [--shots <dir>]

Checks, per engine:
  list         the Issues layout opens on the list, grouped, with tab counts,
               and no right-panel toggle in the titlebar;
               j/k move the active row
  create       New issue is one prompt; Create issue starts the default agent
               and adds a row under Working, led by it
  peek         Space peeks the active row, with its description read
  peek-escape  Escape closes the peek and focus is back on the list
  page         Enter opens the issue's page; Hand off offers agents that
               start a new thread first; Back returns to the list
  sub-issues   a parent's page says "1 of 5 done" over an 80x3 bar, five 36px
               rows by status with the child closed long ago last; a row opens
               its page, and that child is not on the list
  board        Board shows five columns with their counts
  virtual      a column of thousands draws at most a screenful of cards
  move         Space, Left, Space moves the new card to Todo, and it settles
  settings     Settings › Workspace › Layout offers Issues third, chosen
  source       the project's settings change its issues to a GitHub repository,
               and the bar stops offering New issue
  narrow       at 900px wide the board gives way to the list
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
    const title = "Checked by the issues board script"
    const loaded = await attempt(rep, { ...base, name: "list" }, async () => {
      opened = await openPage(browser, {
        url: seeded.href,
        layout: "issues",
        readySelector: ".issues-view",
      })
      const { page } = opened
      await need(page, ".issues-list", "the list")
      await page.waitForFunction(
        () => document.querySelectorAll(".issues-list-row").length > 0,
      )
      const groups = await page.locator(".issues-list-group").count()
      if (groups === 0) throw new Error("the list has no groups")
      const panelToggles = await page.locator(".workspace-titlebar-trailing").count()
      if (panelToggles !== 0) throw new Error("the titlebar offers the right panel")
      const tabs = await page.locator(".issues-tab").allInnerTexts()
      if (!/^Active\s*\d+/.test(tabs[0]?.trim() ?? ""))
        throw new Error(`tabs read ${tabs.join(" | ")}`)
      await page.locator(".issues-list").focus()
      await page.keyboard.press("j")
      await page.keyboard.press("j")
      const active = await page.locator(".issues-list-row[data-active]").count()
      if (active !== 1) throw new Error(`${active} rows active after j j`)
      const chosen = await page.locator(".issues-list-row[data-active]").innerText()
      await page.getByRole("tab", { name: /^Done/ }).click()
      await page.locator(".issues-list").focus()
      await page.keyboard.press("Enter")
      await page.keyboard.press("Space")
      await page.waitForTimeout(300)
      if (await page.locator(".issues-peek, .issues-page").count())
        throw new Error(`a hidden row opened from the Done tab: ${chosen.split("\n")[0]}`)
      await page.getByRole("tab", { name: /^Active/ }).click()
      if (shots) await page.screenshot({ path: `${shots}/issues-list-${engine}.png` })
      return { groups, tabs: tabs.length }
    })
    if (!loaded.ok) {
      await opened?.close()
      return
    }
    const { page } = opened
    await attempt(rep, { ...base, name: "create" }, async () => {
      await page.getByRole("button", { name: "New issue", exact: true }).click()
      const dialog = page.getByRole("dialog")
      await dialog.locator("textarea").fill(`${title}. More words.`)
      const top = await page
        .locator(".issues-new")
        .evaluate((each) => each.getBoundingClientRect().top / innerHeight)
      if (top > 0.2) throw new Error(`the prompt opens ${Math.round(top * 100)}% down`)
      await page.waitForFunction(() => {
        const surface = document.querySelector(".issues-new [data-slot='dialog-surface']")
        return surface && getComputedStyle(surface).opacity === "1"
      })
      if (shots) await page.screenshot({ path: `${shots}/issues-new-${engine}.png` })
      await dialog.getByRole("button", { name: "Create issue", exact: true }).click()
      await page.locator(".issues-new").waitFor({ state: "detached" })
      const row = page.locator(".issues-list-row", { hasText: title })
      await row.waitFor()
      const status = await row.locator(".issues-column-ring").getAttribute("data-status")
      if (status !== "working") throw new Error(`a new issue stood in ${status}`)
      const lead = (await row.locator(".issue-who").textContent())?.trim()
      if (!lead) throw new Error("a new issue has no lead agent")
      return { lead }
    })
    await attempt(rep, { ...base, name: "peek" }, async () => {
      await page.locator(".issues-list").focus()
      await page.keyboard.press("j")
      await page.keyboard.press("Space")
      await need(page, ".issues-peek .issue-detail", "the peek")
      await page.waitForFunction(
        () =>
          !document
            .querySelector(".issues-peek .issue-detail")
            ?.textContent?.includes("Reading"),
      )
      if (shots) await page.screenshot({ path: `${shots}/issues-peek-${engine}.png` })
      const closesOnAButton = await page.evaluate(() => {
        const button = document.querySelector(".issues-peek-body button")
        if (!button) return "no button"
        const press = new KeyboardEvent("keydown", {
          key: " ",
          bubbles: true,
          cancelable: true,
        })
        button.dispatchEvent(press)
        return press.defaultPrevented
      })
      if (closesOnAButton !== false)
        throw new Error(`Space on a peek button: ${closesOnAButton}`)
      await need(page, ".issues-peek .issue-detail", "the peek after Space on a button")
      return {}
    })
    await attempt(rep, { ...base, name: "peek-escape" }, async () => {
      await page.keyboard.press("Escape")
      await page.locator(".issues-peek").waitFor({ state: "detached" })
      const back = await page
        .waitForFunction(
          () => document.activeElement?.classList.contains("issues-list"),
          undefined,
          { timeout: 2_000 },
        )
        .then(() => true)
        .catch(() => false)
      if (!back) throw new Error("focus did not return to the list after Escape")
      return {}
    })
    await attempt(rep, { ...base, name: "page" }, async () => {
      await page.keyboard.press("Enter")
      await need(page, ".issues-page .issue-detail", "the issue page")
      const focused = await page.evaluate(() =>
        Boolean(document.activeElement?.closest(".issues-view[data-showing='page']")),
      )
      if (!focused) throw new Error("focus is not on the issue page after Enter")
      await need(page, ".issues-page .issue-owner", "the owner line")
      await need(page, ".issues-page .issue-comment-box", "the comment box")
      await page.waitForFunction(
        () =>
          !document
            .querySelector(".issues-page .issue-detail")
            ?.textContent?.includes("Reading"),
      )
      if (shots) await page.screenshot({ path: `${shots}/issues-page-${engine}.png` })
      await page
        .locator(".issues-page")
        .getByRole("button", { name: "Hand off" })
        .first()
        .click()
      const picker = page.locator(".issues-thread-dialog")
      await picker.waitFor()
      const agents = await picker
        .getByRole("list", { name: "Start a new thread" })
        .locator(".issue-thread")
        .count()
      if (agents === 0) throw new Error("hand off offers no agent to start a new thread")
      if (shots) await page.screenshot({ path: `${shots}/issues-hand-off-${engine}.png` })
      await picker.getByRole("button", { name: "Close" }).click()
      await picker.waitFor({ state: "hidden" })
      await page.waitForFunction(
        () => document.activeElement?.textContent?.trim() === "Hand off",
      )
      await page.keyboard.press("Escape")
      await need(page, ".issues-list", "the list again")
      const listFocused = await page
        .waitForFunction(
          () => document.activeElement?.classList.contains("issues-list"),
          undefined,
          { timeout: 2_000 },
        )
        .then(() => true)
        .catch(() => false)
      if (!listFocused) throw new Error("focus did not return to the list from the page")
      await page.keyboard.press("Enter")
      await need(page, ".issues-page .issue-detail", "the issue page again")
      await page.getByRole("button", { name: "Back to the issues" }).click()
      await need(page, ".issues-list", "the list after Back")
      return {}
    })
    await attempt(rep, { ...base, name: "sub-issues" }, async () => {
      const parent = page.locator(".issues-list-row", { hasText: "Gateways everywhere" })
      const tally = await parent.first().locator(".issues-list-subs").textContent()
      if (tally !== "1/5") throw new Error(`the list row says ${tally}`)
      const chips = await parent
        .first()
        .locator(".issues-list-labels > span:not([class])")
        .count()
      if (chips) throw new Error(`the list row still shows ${chips} label chips`)
      const place = await parent
        .first()
        .locator(".issues-list-place")
        .getAttribute("data-place")
      if (place !== "local") throw new Error(`the list row's lead runs on ${place}`)
      await parent.first().click()
      const section = page.locator(".issues-page .issue-subs")
      await section.waitFor()
      await page.waitForFunction(
        () =>
          document.querySelector(".issues-page .issue-subs")?.dataset.reading ===
            undefined &&
          document.querySelectorAll(".issues-page .issue-sub").length === 5,
      )
      const read = await section.evaluate((root) => {
        const meter = root.querySelector("[role='meter']")
        const fill = meter?.querySelector("[data-slot='meter-fill']")
        const rows = [...root.querySelectorAll(".issue-sub")]
        return {
          count: root.querySelector(".issue-subs-count")?.textContent,
          meter: meter?.getBoundingClientRect().width,
          meterHeight: meter?.getBoundingClientRect().height,
          fill: fill?.getBoundingClientRect().width,
          heights: rows.map((row) => row.getBoundingClientRect().height),
          order: rows.map((row) => row.getAttribute("data-status")),
          last: rows.at(-1)?.querySelector(".issue-sub-title")?.textContent,
          noOne: rows.filter((row) => row.textContent?.includes("No one")).length,
        }
      })
      for (const [status, count] of [
        ["Working", 3],
        ["Todo", 1],
        ["Done", 1],
      ]) {
        const said = await section
          .getByRole("button", { name: new RegExp(`^${status}\\b`) })
          .count()
        if (said !== count)
          throw new Error(`${said} rows say ${status} to a screen reader, not ${count}`)
      }
      if (read.count !== "1 of 5 done") throw new Error(`the tally reads ${read.count}`)
      if (Math.round(read.meter) !== 80 || Math.round(read.meterHeight) !== 3)
        throw new Error(`the bar is ${read.meter}x${read.meterHeight}`)
      if (Math.abs(read.fill - 16) > 1)
        throw new Error(`the bar fills ${read.fill}px of 80`)
      if (read.heights.some((height) => Math.round(height) !== 36))
        throw new Error(`rows are ${read.heights.join(", ")}px tall`)
      const order = ["working", "working", "working", "todo", "done"]
      if (JSON.stringify(read.order) !== JSON.stringify(order))
        throw new Error(`rows stand ${read.order.join(", ")}`)
      if (!read.last?.startsWith("Declare two gateways"))
        throw new Error(`the old done child is missing: last row ${read.last}`)
      if (read.noOne !== 1) throw new Error(`${read.noOne} rows say No one`)
      if (shots) {
        await section.scrollIntoViewIfNeeded()
        await page.screenshot({ path: `${shots}/issues-sub-issues-${engine}.png` })
      }
      const oldChild = await section
        .locator(".issue-sub")
        .last()
        .locator(".issue-sub-number")
        .textContent()
      await section.locator(".issue-sub").last().click()
      await page
        .locator(".issues-page .issue-detail-title", { hasText: "Declare two gateways" })
        .waitFor()
      await page.getByRole("button", { name: "Back to the issues" }).click()
      await need(page, ".issues-list", "the list after a sub-issue")
      await page.getByRole("tab", { name: /^All/ }).click()
      const leaked = await page
        .locator(".issues-list-row .issue-number")
        .filter({ hasText: new RegExp(`^${oldChild}$`) })
        .count()
      await page.getByRole("tab", { name: /^Active/ }).click()
      if (leaked) throw new Error("a sub-issue closed long ago is on the list")
      return read
    })
    await attempt(rep, { ...base, name: "board" }, async () => {
      await page.getByRole("tab", { name: /^All/ }).click()
      await page.getByRole("button", { name: "Board", exact: true }).click()
      await need(page, ".issues-board", "the board")
      await page.waitForFunction(
        () => document.querySelectorAll(".issue-card").length > 0,
      )
      const heads = await page.locator(".issues-column-name").allTextContents()
      if (heads.join(",") !== "Backlog,Todo,Working,Review,Done")
        throw new Error(`columns are ${heads.join(",")}`)
      await page.getByRole("tab", { name: /^Active/ }).click()
      const active = await page.locator(".issues-column-name").allTextContents()
      if (active.join(",") !== "Todo,Working,Review")
        throw new Error(`the Active tab's board shows ${active.join(",")}`)
      await page.getByRole("tab", { name: /^All/ }).click()
      await page.waitForFunction(
        () => document.querySelectorAll(".issues-column-name").length === 5,
      )
      if (shots) await page.screenshot({ path: `${shots}/issues-board-${engine}.png` })
      return { columns: heads.length }
    })
    await attempt(rep, { ...base, name: "virtual" }, async () => {
      const counts = await page.locator(".issues-column-count").allTextContents()
      const drawn = await page.locator(".issue-card").count()
      const total = counts.reduce((sum, n) => sum + Number(n), 0)
      if (total > 200 && drawn >= total)
        throw new Error(`drew ${drawn} of ${total} cards`)
      return { total, drawn }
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
          found?.closest("[data-status]")?.getAttribute("data-status") === "todo" &&
          !found.querySelector("[data-pending]")
        )
      }, title)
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
      await page.waitForFunction(
        () =>
          ![...document.querySelectorAll(".issues-header button")].some(
            (button) => button.textContent?.trim() === "New issue",
          ),
      )
      return {}
    })
    await attempt(rep, { ...base, name: "narrow" }, async () => {
      await page.setViewportSize({ width: 900, height: 800 })
      await need(page, ".issues-list", "the list")
      if (shots) await page.screenshot({ path: `${shots}/issues-narrow-${engine}.png` })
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
