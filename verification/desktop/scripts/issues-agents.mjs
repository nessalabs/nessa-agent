#!/usr/bin/env node
import { attempt } from "./lib/cli.mjs"
import { need, openPage, withEngines } from "./lib/browser.mjs"
import { main } from "./lib/run.mjs"
import { css, keys } from "./lib/selectors.mjs"

const meta = {
  name: "issues-agents",
  summary:
    "Issues layout: the Agents place lists each project's coordinator beside its chat",
  defaults: { engine: "chromium,webkit", layout: "issues" },
  help: `
Usage: node verification/desktop/scripts/issues-agents.mjs [options] [--shots <dir>]

Checks, per engine:
  agents       ⇧⌘A and the sidebar's Agents row go to the Agents place, not
               the overview, and it stays; one row per
               project coordinator, waiting on you first, the one not yet
               begun last and saying it starts with the first message
  choose       a row opens its coordinator's chat beside the list, the row
               is current and the place stays
  keys         j/k walk the rows and Enter opens the active one
  start        the coordinator not yet begun opens its first message, twice
               without a second chat
  agents-virtual  10,000 sessions draw only a screenful of rows
  agents-narrow   under 760px any chat opening, ⌘N included, shows the chat;
                  Back, or closing the chat, returns to the list
  console      no console.error / pageerror`,
}

const shots = (() => {
  const at = process.argv.indexOf("--shots")
  return at > 0 ? process.argv[at + 1] : undefined
})()

const seededAt = (url, sessions) => {
  const seeded = new URL(url)
  seeded.search = `?seeded=1574&now=1764500000000&sessions=${sessions}&longTranscripts=1&messages=4&messageCharacters=200&coordinators=1`
  return seeded.href
}

const rows = (page) =>
  page.locator(css.issuesAgentRow).evaluateAll((each) =>
    each.map((row) => ({
      project: row.getAttribute("data-agent-row"),
      group: row.getAttribute("data-group"),
      current: row.getAttribute("aria-current") === "true",
      text: row.textContent?.replace(/\s+/g, " ").trim() ?? "",
    })),
  )

await main(meta, async ({ options, rep, url }) => {
  await withEngines(options, rep, async (engine, browser) => {
    const base = { engine, layout: "issues" }
    let opened
    const loaded = await attempt(rep, { ...base, name: "agents" }, async () => {
      opened = await openPage(browser, {
        url: seededAt(url, 40),
        layout: "issues",
        readySelector: ".issues-view, .issues-panes",
      })
      const { page } = opened
      await page.keyboard.press(keys.overview)
      await need(page, css.issuesAgents, "the Agents place")
      if (await page.locator(css.overview).count())
        throw new Error("⇧⌘A opened the workspace overview")
      await page.locator(".issues-side [data-row]", { hasText: "Issues" }).first().click()
      await need(page, ".issues-view[data-scope='all']", "every issue")
      await page.locator(".issues-side [data-row]", { hasText: "Agents" }).first().click()
      await need(page, css.issuesAgents, "the Agents place from the sidebar")
      if (await page.locator(".workspace-overview-layer, .agents-overview").count())
        throw new Error("the Issues layout drew the workspace overview")
      if (!(await page.locator(css.issuesAgents).count()))
        throw new Error("the Agents place fell back after the sidebar's Agents row")
      if (shots)
        await page.screenshot({ path: `${shots}/agents-from-sidebar-${engine}.png` })
      await page.waitForFunction(
        (row) => document.querySelectorAll(row).length > 0,
        css.issuesAgentRow,
      )
      const listed = await rows(page)
      if (listed.length !== 4) throw new Error(`${listed.length} rows, not 4`)
      const order = ["needsYou", "working", "finished", "earlier"]
      for (let index = 1; index < listed.length; index++)
        if (order.indexOf(listed[index - 1].group) > order.indexOf(listed[index].group))
          throw new Error(
            `rows out of order: ${listed.map((row) => row.group).join(", ")}`,
          )
      const last = listed[listed.length - 1]
      if (!last.text.includes("Starts with your first message."))
        throw new Error(`the coordinator not yet begun reads ${last.text}`)
      const width = await page
        .locator(".issues-agents-list")
        .evaluate((element) => element.getBoundingClientRect().width)
      if (Math.round(width) !== 300)
        throw new Error(`the list is ${width}px wide, not 300`)
      return { rows: listed.length }
    })
    if (!loaded.ok) {
      await opened?.close()
      return
    }
    const { page } = opened
    await attempt(rep, { ...base, name: "choose" }, async () => {
      const first = page.locator(css.issuesAgentRow).first()
      const project = await first.getAttribute("data-agent-row")
      await first.click()
      await page.waitForFunction(
        ([row, project]) =>
          document
            .querySelector(`${row}[data-agent-row="${project}"]`)
            ?.getAttribute("aria-current") === "true",
        [css.issuesAgentRow, project],
      )
      await need(
        page,
        `${css.issuesAgents} .issues-agents-chat ${css.focusedPane}`,
        "the chat",
      )
      if (!(await page.locator(css.issuesAgents).count()))
        throw new Error("choosing a row left the Agents place")
      const current = (await rows(page)).filter((row) => row.current)
      if (current.length !== 1) throw new Error(`${current.length} rows current`)
      await page.waitForTimeout(300)
      if (shots) await page.screenshot({ path: `${shots}/agents-dark-${engine}.png` })
      return {}
    })
    await attempt(rep, { ...base, name: "keys" }, async () => {
      await page.locator(".issues-agents-rows").focus()
      await page.keyboard.press("j")
      const active = await page.locator(`${css.issuesAgentRow}[data-active]`).count()
      if (active !== 1) throw new Error(`${active} rows active after j`)
      const project = await page
        .locator(`${css.issuesAgentRow}[data-active]`)
        .getAttribute("data-agent-row")
      await page.keyboard.press("Enter")
      await page.waitForFunction(
        ([row, project]) =>
          document
            .querySelector(`${row}[data-agent-row="${project}"]`)
            ?.getAttribute("aria-current") === "true",
        [css.issuesAgentRow, project],
      )
      return {}
    })
    await attempt(rep, { ...base, name: "start" }, async () => {
      const row = page.locator(css.issuesAgentRow, {
        hasText: "Starts with your first message.",
      })
      for (let time = 0; time < 2; time++) {
        await row.click()
        await page.waitForFunction(
          (row) =>
            [...document.querySelectorAll(row)].some(
              (each) =>
                each.getAttribute("aria-current") === "true" &&
                each.textContent?.includes("Starts with your first message."),
            ),
          css.issuesAgentRow,
        )
        await need(
          page,
          `${css.issuesAgents} ${css.focusedPane} ${css.paneHome}`,
          "the first message",
        )
      }
      const homes = await page.locator(`${css.issuesAgents} ${css.paneHome}`).count()
      if (homes !== 1) throw new Error(`${homes} first messages open`)
      return {}
    })
    await attempt(rep, { ...base, name: "agents-narrow" }, async () => {
      const shows = () => page.locator(css.issuesAgents).getAttribute("data-shows")
      const until = (want) =>
        page.waitForFunction(
          (want) =>
            document.querySelector(".issues-agents")?.getAttribute("data-shows") === want,
          want,
          { timeout: 3_000 },
        )
      await page.setViewportSize({ width: 900, height: 800 })
      await until("chat").catch(async () => {
        throw new Error(`narrowed with a chosen chat, the place shows ${await shows()}`)
      })
      if (shots)
        await page.screenshot({ path: `${shots}/agents-narrow-chat-${engine}.png` })
      await page.getByRole("button", { name: "Agents", exact: true }).click()
      await until("list").catch(async () => {
        throw new Error(`Back left the place showing ${await shows()}`)
      })
      if (shots)
        await page.screenshot({ path: `${shots}/agents-narrow-list-${engine}.png` })
      await page.locator(css.issuesAgentRow).first().click()
      await until("chat")
      await page.keyboard.press(keys.closePane)
      await until("list").catch(async () => {
        throw new Error(`closing the chat left the place showing ${await shows()}`)
      })
      await page.locator(css.issuesAgentRow).first().click()
      await until("chat")
      await page.keyboard.press(keys.newSession)
      await until("chat").catch(async () => {
        throw new Error(`a new chat left the place showing ${await shows()}`)
      })
      await need(
        page,
        `${css.issuesAgents} ${css.focusedPane} ${css.paneHome}`,
        "the new chat",
      )
      await page.setViewportSize({ width: 1440, height: 900 })
      await until("both")
      return {}
    })
    await attempt(rep, { ...base, name: "console" }, async () => {
      if (opened.heldErrorCount > 0)
        throw new Error(`${opened.heldErrorCount} page errors`)
      return {}
    })
    await opened.close()

    await attempt(rep, { ...base, name: "agents-virtual" }, async () => {
      const big = await openPage(browser, {
        url: seededAt(url, 10_000),
        layout: "issues",
        readySelector: ".issues-view, .issues-panes",
      })
      try {
        const started = Date.now()
        await big.page.keyboard.press(keys.overview)
        await need(big.page, css.issuesAgentRow, "a row", 15_000)
        const drawn = await big.page.locator(css.issuesAgentRow).count()
        if (drawn !== 4) throw new Error(`${drawn} rows drawn for 4 projects`)
        return { ms: Date.now() - started }
      } finally {
        await big.close()
      }
    })
  })
})
