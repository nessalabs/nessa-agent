#!/usr/bin/env node
import { existsSync, mkdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { attempt } from "./lib/cli.mjs"
import { need, openPage, withEngines } from "./lib/browser.mjs"
import { main } from "./lib/run.mjs"

const meta = {
  name: "task-page-shots",
  summary:
    "Task page screenshots beside the mock: a new task, a task with comments, Activity",
  defaults: { engine: "chromium", layout: "issues" },
  options: {
    mock: { type: "string" },
    themes: { type: "string" },
  },
  help: `
Usage: node verification/desktop/scripts/task-page-shots.mjs --shots <dir> [--mock <file>] [--themes dark,light]

Writes, per theme:
  new-<theme>.png        a task with no comments: owner row, then Comments
                         and the comment box, with no empty line in between
  comments-<theme>.png   a task with comments, Comments shown
  activity-<theme>.png   the same task with Activity shown
With --mock (the project tabs mock's HTML file), also writes mock-<state>.png
and beside-<state>.png for the dark shots.

Checks, per state:
  quiet       no "No comments yet." line; the comment box's button never
              looks disabled; the box keeps the rail's column (34px in),
              whether or not the rail has anything on it
  empty send  on a new task, Comment with an empty or blank box sends
              nothing and puts focus in the box`,
}

const size = { width: 1440, height: 900 }

async function openTasks(browser, url, theme) {
  const opened = await openPage(browser, {
    url: new URL(url).href,
    layout: "issues",
    width: size.width,
    height: size.height,
    dsf: 1,
    colorScheme: theme,
    prefs: { "nessa.desktop.theme": JSON.stringify(theme) },
    readySelector: ".issues-view",
  })
  const { page } = opened
  await page.evaluate(
    (dark) => document.documentElement.classList.toggle("dark", dark),
    theme === "dark",
  )
  await need(page, ".issues-list", "the list")
  await page.waitForFunction(
    () => document.querySelectorAll(".issues-list-row").length > 0,
  )
  return opened
}

async function openRow(page, index) {
  await page.locator(".issues-list-row").nth(index).click()
  await need(page, ".issues-page .issue-detail", "the task page")
  await page.waitForFunction(
    () =>
      !document
        .querySelector(".issues-page .issue-detail")
        ?.textContent?.includes("Reading"),
  )
  await page.waitForTimeout(300)
  return Number(
    (
      await page.locator(".issue-activity-head .issues-count").first().innerText()
    ).trim() || "0",
  )
}

async function back(page) {
  await page.getByRole("button", { name: "Back to the tasks" }).click()
  await need(page, ".issues-list", "the list after Back")
}

async function find(page, wanted) {
  const rows = await page.locator(".issues-list-row").count()
  for (let index = 0; index < rows; index += 1) {
    const count = await openRow(page, index)
    if (wanted(count)) return index
    await back(page)
  }
  throw new Error("no seeded task fits this state")
}

async function quiet(page) {
  const facts = await page.evaluate(() => {
    const detail = document.querySelector(".issues-page .issue-detail")
    const button = detail.querySelector(".issue-comment-box button[type='submit']")
    const box = detail.querySelector(".issue-comment-box").getBoundingClientRect()
    const head = detail.querySelector(".issue-activity-head").getBoundingClientRect()
    const rail = detail.querySelectorAll(".issue-timeline > *").length
    return {
      emptyLine: detail.textContent.includes("No comments yet."),
      disabled: button.disabled,
      opacity: Number(getComputedStyle(button).opacity),
      offset: box.left - head.left,
      rail,
    }
  })
  if (facts.emptyLine) throw new Error('the page shows "No comments yet."')
  if (facts.disabled || facts.opacity < 1)
    throw new Error(`the comment button looks disabled: ${JSON.stringify(facts)}`)
  if (Math.abs(facts.offset - 34) > 1)
    throw new Error(`the comment box left the rail's column: ${JSON.stringify(facts)}`)
  return facts
}

async function emptySend(page) {
  const detail = page.locator(".issues-page .issue-detail")
  const field = detail.getByLabel("Leave a comment")
  const button = detail.locator(".issue-comment-box button[type='submit']")
  for (const draft of ["", "   "]) {
    await field.fill(draft)
    await button.click()
    await page.waitForTimeout(300)
    const focused = await page.evaluate(
      () => document.activeElement?.getAttribute("aria-label") === "Leave a comment",
    )
    if (!focused)
      throw new Error(`Comment with ${JSON.stringify(draft)} did not focus the box`)
    const count = (
      await detail.locator(".issue-activity-head .issues-count").first().innerText()
    ).trim()
    if (count !== "" && count !== "0")
      throw new Error(`Comment with ${JSON.stringify(draft)} sent something: ${count}`)
    if ((await detail.locator(".issue-timeline > *").count()) !== 0)
      throw new Error(`Comment with ${JSON.stringify(draft)} put something on the rail`)
  }
  await field.fill("")
}

async function mockShot(browser, file, state, path) {
  const context = await browser.newContext({
    viewport: size,
    deviceScaleFactor: 1,
    colorScheme: "dark",
  })
  try {
    const p = await context.newPage()
    if (state === "new") {
      await p.goto(`file://${file}`)
      await p.click("#new")
      await p.fill("#nd", "Keep command order across a steer")
      await p.click("#nf button.primary")
      await p.waitForTimeout(1800)
    } else {
      await p.goto(`file://${file}#issue-1531`)
      await p.waitForTimeout(400)
      if (state === "activity") await p.click('[data-tlf="all"]')
    }
    await p.waitForTimeout(300)
    await p.screenshot({ path })
  } finally {
    await context.close()
  }
}

async function beside(browser, left, right, path) {
  const context = await browser.newContext({
    viewport: { width: size.width * 2 + 24, height: size.height + 40 },
    deviceScaleFactor: 1,
  })
  try {
    const p = await context.newPage()
    const img = (file) => `data:image/png;base64,${readFileSync(file).toString("base64")}`
    await p.setContent(`<body style="margin:0;background:#222;color:#ddd;font:14px system-ui">
      <div style="display:flex;gap:24px"><figure style="margin:0"><figcaption style="height:40px;line-height:40px">Mock</figcaption><img src="${img(left)}"></figure>
      <figure style="margin:0"><figcaption style="height:40px;line-height:40px">Build</figcaption><img src="${img(right)}"></figure></div></body>`)
    await p.screenshot({ path, fullPage: true })
  } finally {
    await context.close()
  }
}

await main(meta, async ({ options, rep, url }) => {
  const shots = options.shots
  if (!shots) throw new Error("--shots <dir> is required")
  mkdirSync(shots, { recursive: true })
  const themes = (options.themes ?? "dark,light").split(",")
  await withEngines(options, rep, async (engine, browser) => {
    for (const theme of themes) {
      const opened = await openTasks(browser, url, theme)
      const { page } = opened
      try {
        const shoot = async (state) => {
          const app = join(shots, `${state}-${theme}.png`)
          await page.screenshot({ path: app })
          if (options.mock && theme === "dark" && existsSync(options.mock)) {
            const mocked = join(shots, `mock-${state}.png`)
            await mockShot(browser, options.mock, state, mocked)
            await beside(browser, mocked, app, join(shots, `beside-${state}.png`))
          }
          return app
        }
        await attempt(rep, { engine, name: `new-${theme}` }, async () => {
          await find(page, (count) => count === 0)
          const facts = await quiet(page)
          const shot = await shoot("new")
          await emptySend(page)
          return { shot, facts }
        })
        await back(page)
        await attempt(rep, { engine, name: `comments-${theme}` }, async () => {
          await find(page, (count) => count > 0)
          const facts = await quiet(page)
          return { shot: await shoot("comments"), facts }
        })
        await attempt(rep, { engine, name: `activity-${theme}` }, async () => {
          await page
            .locator('.issue-activity-head [data-slot="segmented-control-option"]', {
              hasText: "Activity",
            })
            .click()
          await page.waitForTimeout(300)
          return { shot: await shoot("activity") }
        })
      } finally {
        await opened.context?.close?.()
      }
    }
  })
})
