#!/usr/bin/env node
import { attempt } from "./lib/cli.mjs"
import { need, openPage, withEngines } from "./lib/browser.mjs"
import { main } from "./lib/run.mjs"

const meta = {
  name: "issue-decisions",
  summary: "Issues layout: a thread's question answered inside its issue",
  defaults: { engine: "chromium", layout: "issues" },
  help: `
Usage: node verification/desktop/scripts/issue-decisions.mjs [options] [--shots <dir>]

Checks, per engine:
  inline      a short question lists its choices in the issue's timeline with
              Suggested and what each does; Send waits for a pick
  shared      a pick on the issue shows in Needs you, the same answer
  own-words   "Something else? Write it below." binds the comment box to the
              ask; Cancel gives the box back to comments with the person's
              unsent comment still in it; Send with an empty or blank
              answer sends nothing and puts focus back in the box
  sent        Send answers once: the entry reads Decided with the label and
              Needs you no longer offers it
  full        a question with facts to compare shows "N choices · X suggests Y"
              and Open decision, which opens Needs you on it
  activity    Activity shows "You decided <label>" after a Send, worked out
              from the answer, never written to the issue
  decided     a question the chat's record says was decided reads Decided,
              and Activity shows when it was decided
  console     no console.error / pageerror`,
}

const shots = (() => {
  const at = process.argv.indexOf("--shots")
  return at > 0 ? process.argv[at + 1] : undefined
})()

const theme = process.env.NESSA_VERIFY_SCHEME === "light" ? "light" : "dark"

async function openIssue(page, title) {
  await page.getByRole("tab", { name: /^All/ }).click()
  const row = page.locator(".issues-list-row", { hasText: title })
  await row.first().waitFor({ timeout: 10_000 })
  await row.first().click()
  await page.keyboard.press("Enter")
  const detail = page.locator(
    ".issues-page .issue-detail, .issue-detail[data-variant='page']",
  )
  await detail.first().waitFor({ timeout: 10_000 })
  return detail.first()
}

async function shoot(page, locator, name) {
  if (!shots) return
  await locator.scrollIntoViewIfNeeded()
  await page.waitForTimeout(250)
  await page.screenshot({ path: `${shots}/${name}-${theme}.png` })
}

await main(meta, async ({ options, rep, url }) => {
  await withEngines(options, rep, async (engine, browser) => {
    const base = { engine, layout: "issues" }
    const errors = []
    const opened = await openPage(browser, {
      url,
      layout: "issues",
      readySelector: ".issues-view",
      colorScheme: theme,
      width: 1440,
      height: 900,
    })
    const { page } = opened
    page.on("pageerror", (error) => errors.push(String(error)))
    page.on("console", (message) => {
      if (message.type() === "error") errors.push(message.text())
    })
    let detail
    await attempt(rep, { ...base, name: "inline" }, async () => {
      detail = await openIssue(page, "Decide whether the intro sound plays")
      const entry = detail.locator(
        '[data-question-state="open"][data-question-size="inline"]',
      )
      await need(page, '[data-question-state="open"]', "the open question entry")
      const labels = await entry
        .locator("[data-question-choice]")
        .evaluateAll((each) =>
          each.map((one) => one.getAttribute("data-question-choice")),
        )
      if (labels.join("|") !== "Play it|Leave it off")
        throw new Error(`choices read ${labels.join("|")}`)
      const text = await entry.innerText()
      if (!text.includes("Suggested")) throw new Error("no Suggested mark")
      if (!text.includes("Quiet, once, and never again."))
        throw new Error("no consequence line")
      if (!(await entry.locator("[data-question-send]").isDisabled()))
        throw new Error("Send is live before a pick")
      await entry.locator('[data-question-choice="Leave it off"] input').click()
      if (await entry.locator("[data-question-send]").isDisabled())
        throw new Error("Send stays off after a pick")
      await shoot(page, entry, "inline")
    })
    await attempt(rep, { ...base, name: "shared" }, async () => {
      await page.evaluate(() =>
        window.dispatchEvent(
          new CustomEvent("nessa:open-decisions", {
            detail: { askId: "sample-intro-sound" },
          }),
        ),
      )
      const view = page.locator('[data-decisions-decide="sample-intro-sound"]')
      await view.waitFor({ timeout: 10_000 })
      const checked = await view
        .locator('[data-decisions-choice="Leave it off"] input')
        .isChecked()
      if (!checked) throw new Error("the issue's pick is not picked in Needs you")
      if (shots) await page.screenshot({ path: `${shots}/viewer-shared-${theme}.png` })
      await page.keyboard.press("Escape")
      await page.locator("[data-decisions-view]").waitFor({ state: "detached" })
    })
    await attempt(rep, { ...base, name: "own-words" }, async () => {
      const entry = detail.locator('[data-question-state="open"]')
      const comment = detail.getByLabel("Leave a comment")
      await comment.fill("A comment not sent yet")
      await entry.locator("[data-question-own]").click()
      const box = detail.locator(".issue-comment-box[data-answering]")
      await box.waitFor({ timeout: 5_000 })
      const focused = await page.evaluate(
        () => document.activeElement?.closest("[data-answering]") !== null,
      )
      if (!focused) throw new Error("the bound box did not take focus")
      const answer = box.getByRole("textbox")
      for (const draft of ["", "   "]) {
        await answer.fill(draft)
        await box.locator("[data-question-own-send]").click()
        await page.waitForTimeout(300)
        const back = await page.evaluate(
          () =>
            document.activeElement?.closest("[data-answering]") !== null &&
            document.activeElement?.tagName === "TEXTAREA",
        )
        if (!back)
          throw new Error(`Send with ${JSON.stringify(draft)} did not focus the box`)
        if ((await detail.locator('[data-question-state="open"]').count()) !== 1)
          throw new Error(`Send with ${JSON.stringify(draft)} answered the question`)
      }
      await answer.fill("")
      await page.keyboard.type("Only on the second launch")
      await shoot(page, box, "own-words")
      await box.getByRole("button", { name: "Cancel" }).click()
      await box.waitFor({ state: "detached", timeout: 5_000 })
      const kept = await comment.inputValue()
      if (kept !== "A comment not sent yet")
        throw new Error(`the comment box came back with ${JSON.stringify(kept)}`)
      await comment.fill("")
      await entry.locator('[data-question-choice="Leave it off"] input').click()
    })
    await attempt(rep, { ...base, name: "sent" }, async () => {
      await detail.locator("[data-question-send]").click()
      const decided = detail.locator('[data-question-state="decided"]')
      await decided.waitFor({ timeout: 10_000 })
      const text = await decided.innerText()
      if (!text.includes("Decided") || !text.includes("Leave it off"))
        throw new Error(`the entry reads ${text}`)
      await shoot(page, decided, "decided-here")
    })
    await attempt(rep, { ...base, name: "activity" }, async () => {
      await detail.getByRole("button", { name: "Activity", exact: true }).click()
      const row = detail.locator('.issue-event[data-change="decided"]')
      await row.waitFor({ timeout: 10_000 })
      const text = await row.innerText()
      if (!text.includes("You decided") || !text.includes("Leave it off"))
        throw new Error(`the Activity row reads ${text}`)
      await shoot(page, detail.locator(".issue-activity"), "activity")
      await detail.getByRole("button", { name: "Comments", exact: true }).click()
      await row.waitFor({ state: "detached", timeout: 5_000 })
    })
    await attempt(rep, { ...base, name: "full" }, async () => {
      await page.getByRole("button", { name: "Back to the issues" }).click()
      detail = await openIssue(page, "Send RateLimit headers")
      const entry = detail.locator('[data-question-size="full"]')
      await entry.waitFor({ timeout: 10_000 })
      const text = await entry.innerText()
      if (!text.includes("3 choices") || !text.includes("suggests In the gateway"))
        throw new Error(`the summary reads ${text}`)
      await shoot(page, entry, "full")
      await entry.locator("[data-question-open]").click()
      await page
        .locator('[data-decisions-decide="sample-rate-limit"]')
        .waitFor({ timeout: 10_000 })
      if (shots) await page.screenshot({ path: `${shots}/viewer-full-${theme}.png` })
      await page.keyboard.press("Escape")
      await page.locator("[data-decisions-view]").waitFor({ state: "detached" })
    })
    await attempt(rep, { ...base, name: "decided" }, async () => {
      await page.getByRole("button", { name: "Back to the issues" }).click()
      detail = await openIssue(page, "Cap how many panes")
      const decided = detail.locator('[data-question-state="decided"]')
      await decided.waitFor({ timeout: 10_000 })
      const text = await decided.innerText()
      if (!text.includes("Four")) throw new Error(`the entry reads ${text}`)
      await shoot(page, decided, "decided-record")
      await detail.getByRole("button", { name: "Activity", exact: true }).click()
      const row = detail.locator('.issue-event[data-change="decided"]')
      await row.waitFor({ timeout: 10_000 })
      if (!(await row.innerText()).includes("Four"))
        throw new Error(`the Activity row reads ${await row.innerText()}`)
    })
    await attempt(rep, { ...base, name: "console" }, async () => {
      const real = errors.filter((each) => !each.includes("favicon"))
      if (real.length) throw new Error(real.join("\n"))
    })
    await opened.close()
  })
})
