#!/usr/bin/env node
import { attempt } from "./lib/cli.mjs"
import { need, openPage, withEngines } from "./lib/browser.mjs"
import { main } from "./lib/run.mjs"

const meta = {
  name: "issues-github",
  summary: "Issues: the GitHub chip and the side sheet of an issue's linked work",
  defaults: { engine: "chromium,webkit", layout: "issues" },
  help: `
Usage: node verification/desktop/scripts/issues-github.mjs [options] [--shots <dir>]

Checks, per engine and theme:
  chip      an issue linked to GitHub shows its first pull request, a roll mark
            and how many more links it has
  references  an owner/repo#n in a comment is a quiet link with the GitHub
            mark, opening the issue on github.com, never a pill
  sheet     the chip opens a 440px sheet at the right with each pull request's
            title, meta, checks and footer, and the linked GitHub issues;
            passing checks start folded, running checks start open
  merged    a merged pull request shows no checks, only who merged it
  escape    Escape closes the sheet and focus is back on the chip
  console   no console.error / pageerror`,
}

const shots = (() => {
  const at = process.argv.indexOf("--shots")
  return at > 0 ? process.argv[at + 1] : undefined
})()

async function openIssue(page, title) {
  const row = page.locator(".issues-list-row", { hasText: title }).first()
  await row.waitFor()
  await row.click()
  await page.keyboard.press("Enter")
  await need(page, ".issues-page .issue-detail", "the issue page")
  await page.waitForFunction(
    () => document.querySelector(".issues-page .issue-git-chip svg[data-mark]") !== null,
  )
}

async function openSheet(page) {
  await page.locator(".issues-page .issue-git-chip").click()
  await need(page, ".issues-gsheet .issue-git-pull", "the sheet's pull requests")
  await page.waitForFunction(() => {
    const surface = document.querySelector(".issues-gsheet [data-slot='dialog-surface']")
    return surface && getComputedStyle(surface).opacity === "1"
  })
}

async function closeSheet(page) {
  await page.keyboard.press("Escape")
  await page.locator(".issues-gsheet").waitFor({ state: "detached" })
  await page.keyboard.press("Escape")
  await need(page, ".issues-list", "the list again")
}

await main(meta, async ({ options, rep, url }) => {
  await withEngines(options, rep, async (engine, browser) => {
    for (const scheme of ["dark", "light"]) {
      const base = { engine, layout: "issues", scheme }
      const opened = await openPage(browser, {
        url,
        layout: "issues",
        readySelector: ".issues-view",
        colorScheme: scheme,
        width: 1440,
        height: 900,
      })
      const { page } = opened
      await page.evaluate(
        (scheme) => document.documentElement.classList.toggle("dark", scheme === "dark"),
        scheme,
      )
      try {
        await attempt(rep, { ...base, name: "chip" }, async () => {
          await need(page, ".issues-list", "the list")
          await openIssue(page, "Apply app ownership and grants")
          const chip = await page.locator(".issues-page .issue-git-chip").innerText()
          if (!/#1519/.test(chip) || !/\+3/.test(chip))
            throw new Error(`the chip reads ${JSON.stringify(chip)}`)
          const mark = await page
            .locator(".issues-page .issue-git-chip svg[data-mark]")
            .getAttribute("data-mark")
          if (mark !== "ok") throw new Error(`the chip's mark is ${mark}`)
          if (shots)
            await page.screenshot({
              path: `${shots}/github-chip-${scheme}-${engine}.png`,
            })
          return { chip }
        })
        await attempt(rep, { ...base, name: "references" }, async () => {
          const link = page
            .locator(".issues-page .issue-comment-text a.issue-git-ref")
            .first()
          await link.waitFor()
          const seen = await link.evaluate((anchor) => {
            const style = getComputedStyle(anchor)
            return {
              text: anchor.textContent,
              href: anchor.getAttribute("href"),
              mark: anchor.querySelector("svg.issue-github-mark") !== null,
              background: style.backgroundColor,
              radius: style.borderTopLeftRadius,
              display: style.display,
              color: style.color,
              around: getComputedStyle(anchor.parentElement).color,
              oneLine: anchor.getClientRects().length === 1,
            }
          })
          if (seen.text !== "nessalabs/nessa-agent#1519")
            throw new Error(`the reference reads ${JSON.stringify(seen.text)}`)
          if (seen.href !== "https://github.com/nessalabs/nessa-agent/issues/1519")
            throw new Error(`the reference opens ${seen.href}`)
          if (!seen.mark) throw new Error("the reference has no GitHub mark")
          if (!seen.oneLine)
            throw new Error("the GitHub mark and the reference sit on separate lines")
          if (
            !["rgba(0, 0, 0, 0)", "transparent"].includes(seen.background) ||
            seen.radius !== "0px" ||
            seen.display !== "inline"
          )
            throw new Error(`the reference is drawn as a pill: ${JSON.stringify(seen)}`)
          if (seen.color !== seen.around)
            throw new Error(
              `the reference is louder than its words: ${JSON.stringify(seen)}`,
            )
          if (shots)
            await link.evaluate((anchor) => anchor.scrollIntoView({ block: "center" }))
          if (shots)
            await page.screenshot({
              path: `${shots}/github-references-${scheme}-${engine}.png`,
            })
          return seen
        })
        await attempt(rep, { ...base, name: "sheet" }, async () => {
          await openSheet(page)
          const box = await page.locator(".issues-gsheet").boundingBox()
          if (
            !box ||
            Math.round(box.width) !== 440 ||
            Math.round(1440 - box.x - box.width) !== 8
          )
            throw new Error(`the sheet sits at ${JSON.stringify(box)}`)
          const head = await page.locator(".issue-git-head").innerText()
          if (!head.includes("2 pull requests, 2 issues"))
            throw new Error(`header ${head}`)
          const quiet = await page.evaluate(() => {
            const color = (selector) =>
              getComputedStyle(document.querySelector(selector)).color
            return color(".issue-git-head .issue-git-faint") !== color(".issue-git-head")
          })
          if (!quiet) throw new Error("the sheet's faint words draw as loud as its title")
          const pulls = await page.locator(".issue-git-pull").allInnerTexts()
          if (!pulls[0]?.includes("nessa-agent#1519 · Open · 7 commits"))
            throw new Error(`first pull ${pulls[0]}`)
          if (!pulls[0]?.includes("No conflicts with main"))
            throw new Error(`first pull footer ${pulls[0]}`)
          const folded = await page
            .locator(".issue-git-pull")
            .first()
            .locator("details")
            .evaluate((details) => !details.open)
          if (!folded) throw new Error("passing checks started open")
          if (!pulls[1]?.includes("Merged by Claude after review"))
            throw new Error(`merged pull ${pulls[1]}`)
          if (
            (await page.locator(".issue-git-pull").nth(1).locator("details").count()) !==
            0
          )
            throw new Error("a merged pull request shows checks")
          const issues = await page.locator(".issue-git-issues li").allInnerTexts()
          if (issues.length !== 2 || !issues[0]?.includes("#1453"))
            throw new Error(`linked issues ${issues.join(" | ")}`)
          await page.locator(".issue-git-checks summary").first().click()
          await page.waitForFunction(
            () => document.querySelectorAll(".issue-git-checks[open] li").length === 6,
          )
          if (scheme === "light") {
            await page.locator(".issue-git-checks summary").first().click()
            await page.waitForFunction(
              () => !document.querySelector(".issue-git-checks[open]"),
            )
          }
          await page.waitForTimeout(250)
          if (shots)
            await page.screenshot({
              path: `${shots}/github-sheet-${scheme}-${engine}.png`,
            })
          return { pulls: pulls.length, issues: issues.length }
        })
        await attempt(rep, { ...base, name: "escape" }, async () => {
          await page.keyboard.press("Escape")
          await page.locator(".issues-gsheet").waitFor({ state: "detached" })
          const back = await page
            .waitForFunction(
              () => document.activeElement?.classList.contains("issue-git-chip"),
              undefined,
              { timeout: 2_000 },
            )
            .then(() => true)
            .catch(() => false)
          if (!back) throw new Error("focus did not return to the chip")
          await page.keyboard.press("Escape")
          await need(page, ".issues-list", "the list again")
          return {}
        })
        await attempt(rep, { ...base, name: "running" }, async () => {
          await openIssue(page, "Make each Desktop gateway entry")
          await openSheet(page)
          const open = await page
            .locator(".issue-git-checks")
            .evaluate((details) => details.open)
          if (!open) throw new Error("running checks started folded")
          const summary = await page.locator(".issue-git-checks summary").innerText()
          if (!summary.includes("Checks running") || !summary.includes("3 of 6"))
            throw new Error(`summary ${summary}`)
          const marks = await page
            .locator(".issue-git-checks li svg")
            .evaluateAll((svgs) => svgs.map((svg) => svg.getAttribute("data-mark")))
          if (marks.join() !== "ok,ok,ok,running,waiting,waiting")
            throw new Error(`check marks ${marks.join()}`)
          await page.waitForTimeout(250)
          if (shots)
            await page.screenshot({
              path: `${shots}/github-sheet-running-${scheme}-${engine}.png`,
            })
          await closeSheet(page)
          return {}
        })
        await attempt(rep, { ...base, name: "merged" }, async () => {
          await page.getByRole("tab", { name: /^Done/ }).click()
          await openIssue(page, "Declare two gateways the same person")
          await openSheet(page)
          const text = await page.locator(".issue-git-body").innerText()
          if (!text.includes("Merged") || !text.includes("#893 · closed"))
            throw new Error(`merged sheet ${text}`)
          if (await page.locator(".issue-git-checks").count())
            throw new Error("a merged pull request shows checks")
          await page.waitForTimeout(250)
          if (shots)
            await page.screenshot({
              path: `${shots}/github-sheet-merged-${scheme}-${engine}.png`,
            })
          await closeSheet(page)
          return {}
        })
        await attempt(rep, { ...base, name: "console" }, async () => {
          if (opened.heldErrorCount > 0)
            throw new Error(`${opened.heldErrorCount} page errors`)
          return {}
        })
      } finally {
        await opened.close()
      }
    }
  })
})
