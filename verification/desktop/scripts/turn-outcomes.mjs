#!/usr/bin/env node
/**
 * Turn endings and questions, in the desktop window and the panel at once
 * (`fixtures/turn-outcomes/`): a failure with no reply, a cancellation after
 * a partial reply, an unresolved turn with no diagnostic, the gateway's
 * notice that a review was left out, and three questions. Answering or
 * skipping on the desktop, or a later frame that no longer lists a question,
 * drops that question on both surfaces.
 *
 * The fixture is a page of the dev server's, not of the production build.
 */
import { mkdirSync } from "node:fs"
import { join } from "node:path"
import { attempt, CannotRun } from "./lib/cli.mjs"
import { openPage, withEngines } from "./lib/browser.mjs"
import { main } from "./lib/run.mjs"
import { turnOutcomes as ui } from "./lib/selectors/turns.mjs"

const meta = {
  name: "turn-outcomes",
  summary:
    "turn failures, cancellations, unresolved turns, questions, and a withheld-review notice stay visible",
  defaults: { engine: "chromium,webkit" },
  options: { only: { type: "string" } },
  help: `
Usage: node verification/desktop/scripts/turn-outcomes.mjs [options] [--shots <dir>]

Checks, per engine and layout (--only <names> to pick):
  terminals  the desktop shows Failed with "Provider connection lost",
             Cancelled with "Stopped", and Unresolved with no diagnostic;
             "Check the deploy.", "Halfway", and "Wait." stay on both
             surfaces; those turns do not say "Not sent"; the turn
             stopped at its team's cost limit shows one line, "This team
             reached its cost limit." with Change limit, and no Failed mark
  asked      the notice is "A review was left out of this view." and both
             surfaces show the three questions
  cleared    Staging then Answer drops the first question on both surfaces;
             Skip drops the second; a later frame that no longer lists the
             third drops it on both`,
}

const shownWithinMs = 15_000

async function open(browser, url, layout) {
  const opened = await openPage(browser, {
    url: new URL(ui.page, url).href,
    layout,
    width: 1280,
    height: 1400,
    readySelector: `${ui.panel} [data-slot="questionnaire"]`,
  })
  await opened.page
    .locator(`${ui.desktop} ${ui.question("place")}`)
    .waitFor({ timeout: shownWithinMs })
  return opened
}

/** Visible text of one surface. */
const textOf = (page, surface) => page.locator(surface).innerText()

const checks = {
  async terminals({ browser, url, layout, engine, options }) {
    const opened = await open(browser, url, layout)
    const failures = []
    try {
      const { page } = opened
      const marks = await page
        .locator(`${ui.desktop} ${ui.terminal}`)
        .evaluateAll((nodes) =>
          nodes.map((node) => ({
            status: node.getAttribute("data-turn-terminal"),
            error: node.getAttribute("data-turn-error"),
            label: node.querySelector("span")?.textContent ?? "",
          })),
        )
      const failedRows = await page
        .locator(`${ui.desktop} [data-message-failed]`)
        .evaluateAll((nodes) =>
          nodes.map((node) => ({
            word: node.querySelector(".workspace-message-failed-word")?.textContent,
            title: node.getAttribute("title"),
          })),
        )
      if (
        JSON.stringify(failedRows) !==
        JSON.stringify([{ word: "Failed", title: "Provider connection lost" }])
      )
        failures.push(`desktop failed rows ${JSON.stringify(failedRows)}`)
      const expected = [
        { status: "cancelled", error: "Stopped", label: "Cancelled" },
        { status: "unresolved", error: null, label: "Unresolved" },
      ]
      if (JSON.stringify(marks) !== JSON.stringify(expected))
        failures.push(`desktop marks ${JSON.stringify(marks)}`)
      const costLines = await page
        .locator(`${ui.desktop} [data-usage-stop]`)
        .evaluateAll((nodes) =>
          nodes.map((node) => ({
            scope: node.getAttribute("data-usage-stop"),
            words: node.querySelector("span")?.textContent ?? "",
            change: node.querySelector("button")?.textContent ?? null,
          })),
        )
      const costExpected = [
        {
          scope: "team",
          words: "This team reached its cost limit.",
          change: "Change limit",
        },
      ]
      if (JSON.stringify(costLines) !== JSON.stringify(costExpected))
        failures.push(`desktop cost limit lines ${JSON.stringify(costLines)}`)
      for (const surface of [ui.desktop, ui.panel]) {
        const text = await textOf(page, surface)
        for (const line of ["Check the deploy.", "Halfway", "Wait."])
          if (!text.includes(line)) failures.push(`${surface} is missing ${line}`)
        if (text.includes("Not sent"))
          failures.push(`${surface} says a provider turn was not sent`)
        if (text.includes("OAuth session expired"))
          failures.push(`${surface} repeats an authentication diagnostic`)
      }
      if (options.shots) {
        mkdirSync(options.shots, { recursive: true })
        await page.locator(`${ui.desktop} .workspace-transcript`).screenshot({
          path: join(
            options.shots,
            `turn-outcomes-terminals-desktop-${engine}-${layout}.png`,
          ),
        })
        await page.locator(ui.panel).screenshot({
          path: join(
            options.shots,
            `turn-outcomes-terminals-panel-${engine}-${layout}.png`,
          ),
        })
      }
      await opened.settleRequests()
      return { marks, failures }
    } finally {
      await opened.close()
    }
  },

  async asked({ browser, url, layout }) {
    const opened = await open(browser, url, layout)
    const failures = []
    try {
      const { page } = opened
      const notice = await page.locator(`${ui.desktop} ${ui.notice}`).innerText()
      if (notice !== "A review was left out of this view.")
        failures.push(`notice says "${notice}"`)
      for (const surface of [ui.desktop, ui.panel]) {
        const text = await textOf(page, surface)
        for (const line of [
          "Where should this land?",
          "When should it ship?",
          "Who should hear?",
        ])
          if (!text.includes(line)) failures.push(`${surface} is missing ${line}`)
      }
      await opened.settleRequests()
      return { notice, failures }
    } finally {
      await opened.close()
    }
  },

  async cleared({ browser, url, layout, engine, options }) {
    const opened = await open(browser, url, layout)
    const failures = []
    try {
      const { page } = opened
      if (options.shots) {
        mkdirSync(options.shots, { recursive: true })
        await page.locator(`${ui.desktop} ${ui.question("place")}`).screenshot({
          path: join(
            options.shots,
            `turn-outcomes-cleared-desktop-${engine}-${layout}.png`,
          ),
        })
        await page
          .locator(`${ui.panel} [data-slot="questionnaire"]`)
          .first()
          .screenshot({
            path: join(
              options.shots,
              `turn-outcomes-cleared-panel-${engine}-${layout}.png`,
            ),
          })
      }
      const place = page.locator(`${ui.desktop} ${ui.question("place")}`)
      await place.locator(ui.choice, { hasText: "Staging" }).click()
      await place.locator("button", { hasText: "Answer" }).click()
      await place.waitFor({ state: "detached", timeout: shownWithinMs })
      const when = page.locator(`${ui.desktop} ${ui.question("when")}`)
      await when.locator("button", { hasText: "Skip" }).click()
      await when.waitFor({ state: "detached", timeout: shownWithinMs })
      await page.evaluate(() => window.__outcomes.forget("elsewhere"))
      await page
        .locator(`${ui.desktop} ${ui.question("elsewhere")}`)
        .waitFor({ state: "detached", timeout: shownWithinMs })
      for (const surface of [ui.desktop, ui.panel]) {
        const text = await textOf(page, surface)
        for (const line of [
          "Where should this land?",
          "When should it ship?",
          "Who should hear?",
        ])
          if (text.includes(line)) failures.push(`${surface} still shows ${line}`)
      }
      const kept = await textOf(page, ui.desktop)
      const failedRow = await page
        .locator(`${ui.desktop} [data-message-failed][title="Provider connection lost"]`)
        .count()
      if (failedRow !== 1 || !kept.includes("Halfway"))
        failures.push("answering a question dropped the turn outcomes")
      await opened.settleRequests()
      return { failures }
    } finally {
      await opened.close()
    }
  },
}

await main(meta, async ({ options, rep, url }) => {
  const page = await fetch(new URL(ui.page, url)).then(
    (response) => (response.ok ? response.text() : ""),
    () => "",
  )
  if (!page.includes(`<title>${ui.title}</title>`))
    throw new CannotRun(
      `${ui.page} is not served at ${url}: the fixture is the dev server's (--mode dev)`,
    )
  const only = options.only ? options.only.split(",") : null
  await withEngines(options, rep, async (engine, browser) => {
    for (const layout of options.layouts)
      for (const [name, check] of Object.entries(checks)) {
        if (only && !only.includes(name)) continue
        await attempt(rep, { name, engine, layout }, () =>
          check({ browser, url, layout, engine, options }),
        )
      }
  })
})
