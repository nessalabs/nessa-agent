#!/usr/bin/env node
import assert from "node:assert/strict"
import { attempt, chosen } from "./lib/cli.mjs"
import { openPage, withEngines } from "./lib/browser.mjs"
import { main } from "./lib/run.mjs"
import { sharesPreview } from "./lib/selectors.mjs"

const issue = "Frost dates come out a week early"
const sessionId = "gw:guest%003Akey-mira-mac.1:chat-beds"

const checks = {
  async draft(page) {
    await page.getByRole("button", { name: new RegExp(issue) }).click()
    const editor = page.getByRole("textbox", { name: "Leave a comment" })
    await editor.fill("Unsent planting note")
    await page.getByRole("button", { name: "Disconnect gateway" }).click()
    await page
      .getByText(/is away\. This issue opens again/)
      .waitFor({ state: "attached" })
    await editor.waitFor({ state: "hidden" })
    await page.getByRole("button", { name: "Reconnect gateway" }).click()
    const draft = await editor.inputValue()
    assert.equal(draft, "Unsent planting note")
    await page.getByRole("button", { name: "Comment", exact: true }).click()
    const posted = page.getByText(draft, { exact: true })
    await posted.waitFor()
    const postedComments = await posted.count()
    assert.equal(postedComments, 1)
    return { measured: { draftCharacters: draft.length, postedComments } }
  },
  async chat(page) {
    await page.getByRole("button", { name: new RegExp(issue) }).click()
    await page.getByRole("button", { name: "Raised bed layout", exact: true }).click()
    const scenario = page.locator(sharesPreview.activeScenario)
    await scenario.waitFor()
    assert.equal(await scenario.getAttribute("data-active-session"), sessionId)
    return { measured: { sessionId } }
  },
  async names(page) {
    await page.getByRole("button", { name: new RegExp(issue) }).click()
    const detail = page.getByRole("article", { name: new RegExp(issue) })
    await detail.getByText("Mira’s issue", { exact: true }).waitFor()
    await detail.getByText(/opened by Kai /).waitFor()
    assert.equal(await detail.getByText(/Local Mira|Local Kai/).count(), 0)
    return { measured: { linkedNames: 2, localNames: 0 } }
  },
  async feed(page) {
    await page.getByRole("button", { name: /Garden planner/ }).click()
    await page.locator(sharesPreview.tasks).click()
    await page.locator(sharesPreview.taskRow).first().waitFor()
    const subscriptions = page.locator(sharesPreview.taskSubscriptions)
    assert.equal(await subscriptions.getAttribute("data-task-subscriptions"), "1")
    await page.getByRole("button", { name: "Update another gateway" }).click()
    await page.locator(sharesPreview.otherGateway).waitFor()
    await page.evaluate(
      () =>
        new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))),
    )
    assert.equal(await subscriptions.getAttribute("data-task-subscriptions"), "1")
    return { measured: { subscriptionsBefore: 1, subscriptionsAfter: 1 } }
  },
}

await main(
  {
    name: "shared-work",
    summary:
      "A shared issue keeps its draft, opens its chat, and names linked members; unrelated updates leave the task feed open",
    defaults: { engine: "chromium,webkit" },
    options: { only: { type: "string" } },
  },
  async ({ options, rep, url }) => {
    const cases = chosen(options.only, Object.keys(checks), options.list)
    await withEngines(options, rep, async (engine, browser) => {
      for (const name of cases) {
        await attempt(rep, { name, engine }, async () => {
          const opened = await openPage(browser, {
            url: new URL(sharesPreview.scenario, url).href,
            readySelector: sharesPreview.ready,
          })
          try {
            opened.page.setDefaultTimeout(8_000)
            return await checks[name](opened.page)
          } finally {
            await opened.close()
          }
        })
      }
    })
  },
)
