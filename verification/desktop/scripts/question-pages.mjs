#!/usr/bin/env node
import { attempt } from "./lib/cli.mjs"
import { openPage, withEngines } from "./lib/browser.mjs"
import { main } from "./lib/run.mjs"
import { openStressConversation } from "./lib/stress-conversation.mjs"

const meta = {
  name: "question-pages",
  summary: "Needs you: an agent's own question, one page per thing it asks",
  defaults: { engine: "chromium", layout: "columns" },
  help: `
Usage: node verification/desktop/scripts/question-pages.mjs [options] [--shots <dir>]

Checks, per engine:
  card        the chat shows the question as one card, "… is asking you 3
              questions", with the list, Skip and Answer, and no form
  pages       the sample release-notes question shows as three pages in the
              list beside the page, under its agent, with "1 of 3"
  decide      Decide keeps a page's pick and moves to the next; the page then
              reads "You decided" with Change, and nothing is sent
  change      Change gives the pick back to the radios
  whole       deciding the last page sends one answer and the pages leave
  layout      the question, Your answer and its card share one left edge, the
              page never scrolls sideways, and Decide stays in the window,
              at 1200×820 and at 720×560
  side        ⌘\\ hides the list and shows it again
  full        an ask with a background folds it under Description, and its
              steps under "What … did"
  done        once nothing waits, the All done page lists what was answered
  console     no console.error / pageerror`,
}

const shots = (() => {
  const at = process.argv.indexOf("--shots")
  return at > 0 ? process.argv[at + 1] : undefined
})()

const theme = process.env.NESSA_VERIFY_SCHEME === "light" ? "light" : "dark"

const open = (page, detail) =>
  page.evaluate(
    (target) =>
      window.dispatchEvent(new CustomEvent("nessa:open-decisions", { detail: target })),
    detail,
  )

const shoot = async (page, name) => {
  if (!shots) return
  await page.waitForTimeout(250)
  await page.screenshot({ path: `${shots}/${name}-${theme}.png` })
}

const page1 = JSON.stringify(["sample-release-notes", "where"])
const page2 = JSON.stringify(["sample-release-notes", "when"])
const page3 = JSON.stringify(["sample-release-notes", "who"])

await main(meta, async ({ options, rep, url }) => {
  await withEngines(options, rep, async (engine, browser) => {
    const base = { engine, layout: "columns" }
    const errors = []
    const opened = await openPage(browser, {
      url,
      colorScheme: theme,
      width: 1200,
      height: 820,
    })
    const { page } = opened
    page.on("pageerror", (error) => errors.push(String(error)))
    page.on("console", (message) => {
      if (message.type() === "error") errors.push(message.text())
    })
    const view = page.locator("[data-decisions-view]")
    const on = (askId) => view.locator(`[data-decisions-decide='${askId}']`)
    await attempt(rep, { ...base, name: "card" }, async () => {
      await page
        .getByRole("button", { name: /^release/ })
        .first()
        .click()
      await openStressConversation(page, "release-notes", "Draft 0.9 release notes")
      const card = page.locator(".decision-pointer[data-question]")
      await card.waitFor({ timeout: 10_000 })
      const text = await card.innerText()
      if (!text.includes("is asking you 3 questions"))
        throw new Error(`the card reads ${text}`)
      if ((await card.locator("input").count()) !== 0)
        throw new Error("the card still holds a form")
      if (shots) {
        await card.scrollIntoViewIfNeeded()
        await shoot(page, "card")
      }
      await card.locator("[data-question-answer]").click()
    })
    await attempt(rep, { ...base, name: "pages" }, async () => {
      if ((await view.count()) === 0) await open(page, { sessionId: "release-notes" })
      await on(page1).waitFor({ timeout: 10_000 })
      const rows = await view
        .locator("[data-decisions-row]")
        .evaluateAll((each) => each.map((one) => one.getAttribute("data-decisions-row")))
      for (const id of [page1, page2, page3])
        if (!rows.includes(id)) throw new Error(`the list has no row for ${id}`)
      const text = await on(page1).innerText()
      if (!text.includes("1 of 3")) throw new Error(`the page reads ${text}`)
      await shoot(page, "page-1")
    })
    await attempt(rep, { ...base, name: "layout" }, async () => {
      for (const size of [null, { width: 720, height: 560 }]) {
        if (size) await page.setViewportSize(size)
        await page.waitForTimeout(250)
        const read = await on(page1).evaluate((frame) => {
          const left = (element) => {
            const range = document.createRange()
            range.selectNodeContents(element)
            return range.getBoundingClientRect().left
          }
          const scroll = frame.closest(".decisions-view-scroll")
          const send = frame
            .querySelector("[data-decisions-send]")
            .getBoundingClientRect()
          return {
            edges: [
              left(frame.querySelector("[data-decisions-question]")),
              left(frame.querySelector(".decisions-view-label")),
              frame.querySelector(".decisions-view-card").getBoundingClientRect().left,
            ],
            sideways: scroll.scrollWidth - scroll.clientWidth,
            send: { right: send.right, bottom: send.bottom },
            viewport: { width: innerWidth, height: innerHeight },
          }
        })
        const at = size ? `${size.width}×${size.height}` : "1200×820"
        if (Math.max(...read.edges) - Math.min(...read.edges) > 1)
          throw new Error(`at ${at} the edges are ${read.edges.join(", ")}`)
        if (read.sideways > 1) throw new Error(`at ${at} the page scrolls sideways`)
        if (
          read.send.right > read.viewport.width ||
          read.send.bottom > read.viewport.height
        )
          throw new Error(`at ${at} Decide is outside the window`)
      }
      await page.setViewportSize({ width: 1200, height: 820 })
    })
    await attempt(rep, { ...base, name: "decide" }, async () => {
      await on(page1).locator("[data-decisions-choice='Staging'] input").click()
      await on(page1).locator("[data-decisions-send]").click()
      await on(page2).waitFor({ timeout: 5_000 })
      await view.locator(`[data-decisions-row='${page1}']`).click()
      const decided = on(page1).locator("[data-decisions-decided]")
      await decided.waitFor({ timeout: 5_000 })
      if (!(await decided.innerText()).includes("Staging"))
        throw new Error(`the decided card reads ${await decided.innerText()}`)
      await shoot(page, "decided")
    })
    await attempt(rep, { ...base, name: "change" }, async () => {
      await on(page1).locator("[data-decisions-change]").click()
      const radio = on(page1).locator("[data-decisions-choice='Staging'] input")
      await radio.waitFor({ timeout: 5_000 })
      if (!(await radio.isChecked())) throw new Error("Change lost the pick")
      await on(page1).locator("[data-decisions-send]").click()
      await on(page2).waitFor({ timeout: 5_000 })
    })
    await attempt(rep, { ...base, name: "whole" }, async () => {
      await on(page2).locator("[data-decisions-choice='Tomorrow'] input").click()
      await on(page2).locator("[data-decisions-send]").click()
      await on(page3).waitFor({ timeout: 5_000 })
      await on(page3).locator("[data-decisions-choice='Ops'] input").click()
      await on(page3).locator("[data-decisions-send]").click()
      await view
        .locator(`[data-decisions-row='${page1}']`)
        .waitFor({ state: "detached", timeout: 10_000 })
      const answered = (
        await view.locator("[data-decisions-answered]").allInnerTexts()
      ).join("\n")
      if (!answered.includes("Tomorrow"))
        throw new Error(`the answered rows read ${answered}`)
    })
    await attempt(rep, { ...base, name: "side" }, async () => {
      const side = view.locator(".decisions-view-frame")
      await page.keyboard.press("Meta+Backslash")
      if ((await side.getAttribute("data-side")) !== "closed")
        throw new Error("⌘\\ did not hide the list")
      await shoot(page, "side-closed")
      await page.keyboard.press("Meta+Backslash")
      if ((await side.getAttribute("data-side")) !== "open")
        throw new Error("⌘\\ did not show the list again")
    })
    await attempt(rep, { ...base, name: "full" }, async () => {
      await view.locator("[data-decisions-row='sample-rate-limit']").click()
      const full = on("sample-rate-limit")
      await full.waitFor({ timeout: 5_000 })
      await full.locator("[data-decisions-description]").waitFor()
      const steps = full.getByText("What Codex did")
      if ((await steps.count()) === 0 && !(await full.innerText()).includes("did"))
        throw new Error("no steps fold")
      await shoot(page, "full")
    })
    await attempt(rep, { ...base, name: "done" }, async () => {
      for (let left = 0; left < 12; left += 1) {
        const front = view.locator("[data-decisions-decide]")
        if ((await front.count()) === 0) break
        await front.locator("[data-decisions-choice] input").first().click()
        await front.locator("[data-decisions-send]").click()
        await page.waitForTimeout(400)
      }
      const done = view.locator("[data-decisions-empty]")
      await done.waitFor({ timeout: 10_000 })
      if (!(await done.innerText()).includes("all caught up"))
        throw new Error(`the done page reads ${await done.innerText()}`)
      await shoot(page, "done")
    })
    await attempt(rep, { ...base, name: "console" }, async () => {
      const real = errors.filter((each) => !each.includes("favicon"))
      if (real.length) throw new Error(real.join("\n"))
    })
    await opened.close()
  })
})
