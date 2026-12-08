import { css, keys } from "../lib/selectors.mjs"
import { join } from "node:path"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { fold, makeChannel } from "../lib/stress-shared.mjs"
import {
  chooseLayout,
  openProjectTab,
  projectShot,
} from "../lib/stress-shared/issues.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "projectTabs",
  default: 1,
  what: "times a project's page is walked in the Issues layout: a click opens its lead tab, a New tab's Tasks tile opens Tasks, a ⌘-clicked row opens a task tab behind, that tab shows the task and Back the Tasks tab, closing it shows its neighbour, New chat and Browser open their tabs, another project and back keeps the front tab, a double click puts the caret in the lead's composer, a board column holds its cards and a click on a card opens it, ⌘N opens New task, and a lead reads as its thread's name, never its brief; ⌘L selects a browser's address, ⌘T opens a New tab with the caret in its field and no focus ring, ⌘W in the app window, ⌥⌘W and ⌘⇧W in a browser, close the tab in front and leave focus on a tab (never the lead, never a pane under it, never on a held repeat), an address typed there turns it into a browser tab in place, tabs share one width and closing one never widens the rest; a browser tab reads as its page's title, resting on a tab behind the front one opens its card after a delay with the title, host and a picture of that page, the front tab opens none, the page under the card shows its own recent picture, a page playing sound puts a speaker on its tab, a page that moves while hidden drops its old picture, and closing the tab takes its card away",
  shuffled: 410,
}

export default async function projectTabsStep(run, step, failures) {
  const page = run.page
  const made = await makeChannel(run, failures, {
    name: `stress-tabs-r${step.index ?? 0}-s${run.knobs.seed}`,
  })
  if (!made) return
  await chooseLayout(page, "Issues")
  try {
    await page.locator(".issues-side").waitFor({ timeout: 15_000 })
    const projectRow = page.locator(css.issuesProjectRow, { hasText: made.name }).first()
    const tab = (id) => page.locator(`${css.projectTab}[data-tab="${id}"]`)
    const titled = (title) => page.locator(`${css.projectTab}[title="${title}"]`)
    const front = () =>
      page
        .locator(`${css.projectTab}[aria-selected="true"]`)
        .getAttribute("data-tab", { timeout: 2_000 })
        .catch(() => null)
    const frontIs = (want) =>
      waitFor(async () => {
        const at = await front()
        return typeof want === "function" ? want(at) : at === want
      }, 10_000)
    const tabIds = () =>
      page
        .locator(css.projectTab)
        .evaluateAll((tabs) => tabs.map((each) => each.getAttribute("data-tab")))
    await projectRow.click({ timeout: 10_000 })
    await page.locator(css.projectPage).waitFor({ timeout: 10_000 })
    if (!(await frontIs("lead")))
      failures.push(`a project opened on its ${await front()} tab, not its lead`)
    if ((await tab("lead").getAttribute("title")) !== `${made.name} lead`)
      failures.push(`the lead tab reads ${await tab("lead").getAttribute("title")}`)
    const sheet = await page.evaluate(() => {
      const body = document.querySelector(".project-tab-body")
      const strip = document.querySelector(".project-tabs")
      if (!body || !strip) return null
      const panel = getComputedStyle(body)
      const frame = body.getBoundingClientRect()
      return {
        radius: parseFloat(panel.borderTopLeftRadius),
        rim: parseFloat(panel.borderTopWidth),
        stripRule: parseFloat(getComputedStyle(strip).borderBottomWidth),
        right: window.innerWidth - frame.right,
        bottom: window.innerHeight - frame.bottom,
      }
    })
    if (
      !sheet ||
      sheet.radius < 6 ||
      sheet.rim !== 1 ||
      sheet.stripRule !== 0 ||
      sheet.right < 4 ||
      sheet.bottom < 4
    )
      failures.push(
        `the tab body is not one inset rounded sheet: ${JSON.stringify(sheet)}`,
      )
    await projectShot(run, "lead")
    const names = [
      `Tabs first ${step.index ?? 0} ${run.knobs.seed}`,
      `Tabs second ${step.index ?? 0} ${run.knobs.seed}`,
    ]
    for (const title of names)
      await run.client.issues.create({ projectId: made.channelId, title })
    await openProjectTab(page, "Tasks")
    if (!(await frontIs("tasks")))
      failures.push(`a New tab's Tasks left ${await front()} in front`)
    const listRow = page.locator(".issues-list-row", { hasText: names[0] }).first()
    await listRow.waitFor({ timeout: 15_000 })
    await listRow.click({ modifiers: ["ControlOrMeta"] })
    const behind = await waitFor(
      async () => (await titled(names[0]).count()) === 1,
      10_000,
    )
    if (!behind) failures.push("a ⌘-clicked row opened no task tab")
    await projectShot(run, "tasks-list")
    if ((await front()) !== "tasks")
      failures.push(`a ⌘-clicked row brought ${await front()} to the front`)
    if (await page.locator(".issues-page").count())
      failures.push("a ⌘-clicked row opened its page in the Tasks tab")
    const taskTab = await titled(names[0]).getAttribute("data-tab")
    await titled(names[0]).click()
    if (!(await frontIs(taskTab))) failures.push("clicking the task tab did not front it")
    await page
      .locator(".issues-page .issue-detail-title", { hasText: names[0] })
      .waitFor({ timeout: 10_000 })
      .catch(() => failures.push("the task tab does not show the task's page"))
    await projectShot(run, "task-tab")
    await page.getByRole("button", { name: "Back to the tasks" }).click()
    if (!(await frontIs("tasks")))
      failures.push(`Back on a task tab fronted ${await front()}, not Tasks`)
    await titled(names[0]).click()
    await frontIs(taskTab)
    await titled(names[0]).focus()
    await page.keyboard.press("Delete")
    const closed = await waitFor(
      async () => !(await tabIds()).includes(taskTab) && (await front()) === "tasks",
      10_000,
    )
    if (!closed)
      failures.push(
        `closing the front task tab left ${JSON.stringify(await tabIds())} with ${await front()} in front`,
      )
    const refocused = await waitFor(
      () =>
        page.evaluate(
          () =>
            document.activeElement?.getAttribute("role") === "tab" &&
            document.activeElement.getAttribute("aria-selected") === "true",
        ),
      5_000,
    )
    if (!refocused)
      failures.push("closing a tab with Delete left focus off the new front tab")
    await page.keyboard.press("Home")
    const homed = await waitFor(
      () =>
        page.evaluate(
          () =>
            document.activeElement?.getAttribute("data-tab") === "lead" &&
            document.activeElement.getAttribute("aria-selected") === "true",
        ),
      5_000,
    )
    if (!homed)
      failures.push("Home in the tab strip did not move focus and the front to the lead")
    await page.keyboard.press("ArrowRight")
    if (!(await frontIs("tasks")))
      failures.push(`ArrowRight from the lead fronted ${await front()}, not Tasks`)
    await openProjectTab(page, "New chat")
    if (!(await frontIs((at) => at?.startsWith("chat:") ?? false)))
      failures.push(`New chat fronted ${await front()}, not a chat tab`)
    await page
      .locator(`${css.projectPage} .project-chat ${css.field}`)
      .first()
      .waitFor({ timeout: 10_000 })
      .catch(() => failures.push("the new chat tab shows no composer"))
    await projectShot(run, "new-chat")
    if (run.evidence) {
      await page.getByRole("button", { name: "New tab", exact: true }).click()
      await page.locator(".project-new-tab").waitFor({ timeout: 10_000 })
      await projectShot(run, "new-tab")
      await page
        .locator(`${css.projectTab}[aria-selected="true"] .project-tab-close`)
        .click()
      await page.locator(".issues-side-head").hover()
      await projectShot(run, "projects-head")
    }
    await openProjectTab(page, "Browser")
    await projectShot(run, "browser")
    if (!(await frontIs((at) => at?.startsWith("web:") ?? false)))
      failures.push(`Browser fronted ${await front()}, not a browser tab`)
    await projectTabKeys(run, { front, frontIs, tabIds, tab }, failures)
    await browserTabCards(run, { front, frontIs, tab }, failures)
    const kept = await front()
    const other = page
      .locator(css.issuesProjectRow)
      .filter({ hasNotText: made.name })
      .first()
    await other.click()
    await waitFor(
      async () => (await other.getAttribute("aria-current")) === "page",
      10_000,
    )
    await projectRow.click()
    if (!(await frontIs(kept)))
      failures.push(`back on the project ${await front()} is in front, not ${kept}`)
    await projectRow.dblclick()
    if (!(await frontIs("lead"))) failures.push("a double click did not front the lead")
    const typing = await waitFor(
      () =>
        page.evaluate(() =>
          Boolean(
            document.activeElement?.matches(".project-chat .desktop-composer textarea"),
          ),
        ),
      5_000,
    )
    if (!typing) failures.push("a double click left the caret out of the lead's composer")
    await tab("tasks").click()
    await frontIs("tasks")
    await page.getByRole("button", { name: "Board", exact: true }).click()
    await page.locator(".issues-board .issue-card").first().waitFor({ timeout: 10_000 })
    await projectShot(run, "board")
    const fits = await page.locator(".issues-column").evaluateAll((columns) =>
      columns.flatMap((column) => {
        const list = column.querySelector(".issues-column-list")
        const cards = [...column.querySelectorAll(".issue-card")]
        if (!list || cards.length === 0 || list.scrollHeight > list.clientHeight + 1)
          return []
        return [
          {
            status: column.getAttribute("data-status"),
            bottom: column.getBoundingClientRect().bottom,
            last: Math.max(...cards.map((card) => card.getBoundingClientRect().bottom)),
          },
        ]
      }),
    )
    if (fits.length === 0) failures.push("no board column's cards fit to measure")
    for (const each of fits)
      if (each.bottom + 0.5 < each.last)
        failures.push(
          `the ${each.status} column ends at ${each.bottom}, above its last card at ${each.last}`,
        )
    if (run.evidence)
      await page.screenshot({
        path: join(run.evidence, `project-tabs-${run.engine}.png`),
      })
    await page.locator(".issue-card", { hasText: names[1] }).first().click()
    await page
      .locator(".issues-page .issue-detail-title", { hasText: names[1] })
      .waitFor({ timeout: 10_000 })
      .catch(() => failures.push("a click on a board card did not open its page"))
    await page.getByRole("button", { name: "Back to the tasks" }).click()
    await tab("lead").click()
    await frontIs("lead")
    await page.keyboard.press(keys.newSession)
    const dialog = page.getByRole("dialog", { name: "New task" })
    const asked = await dialog
      .waitFor({ timeout: 10_000 })
      .then(() => true)
      .catch(() => false)
    if (!asked) {
      failures.push("⌘N in the Issues layout did not open New task")
      return
    }
    if ((await front()) !== "tasks")
      failures.push(`⌘N on a project left ${await front()} in front, not Tasks`)
    const led = `Tabs led ${step.index ?? 0} ${run.knobs.seed}`
    await dialog.locator("textarea").fill(led)
    await dialog.getByRole("button", { name: "Create task", exact: true }).click()
    await dialog.waitFor({ state: "detached", timeout: 15_000 }).catch(() => {
      failures.push("New task did not close after Create task")
    })
    const leadThread = await waitFor(async () => {
      const { issues } = await run.client.issues.list({ includeClosed: true })
      return issues.find((each) => each.title === led)?.lead?.threadId ?? null
    }, 15_000)
    if (!leadThread) {
      failures.push("the task made with ⌘N has no lead thread")
      return
    }
    run.checked.push(leadThread)
    const named = await waitFor(async () => {
      const { conversations } = await run.client.conversation.list({})
      const title = conversations.find(
        (each) => each.conversationId === leadThread,
      )?.title
      return title && !/^You lead issue/.test(title) ? title : null
    }, 30_000)
    if (!named) failures.push("the lead thread kept the title of its brief")
    await page.getByRole("button", { name: "Board", exact: true }).click()
    const card = page.locator(".issue-card", { hasText: led }).first()
    await card.waitFor({ timeout: 15_000 })
    const cardReads = await waitFor(async () => {
      const text = await card.innerText()
      return !/You lead issue/.test(text) && (!named || text.includes(named))
        ? text
        : null
    }, 15_000)
    if (!cardReads)
      failures.push(
        `the card reads ${fold(await card.innerText())}, not its lead ${JSON.stringify(named)}`,
      )
    await card.click()
    const owner = page.locator(".issues-page .issue-owner")
    await owner.waitFor({ timeout: 10_000 })
    if (/You lead issue/.test(await owner.innerText()))
      failures.push(`the owner row reads ${fold(await owner.innerText())}`)
    await page.getByRole("button", { name: "Back to the tasks" }).click()
  } finally {
    if (await page.getByRole("dialog", { name: "New task" }).count())
      await page.keyboard.press(keys.escape)
    await chooseLayout(page, "Three columns")
    await page
      .locator(`${css.sidebar} nav`)
      .getByText("Conversations", { exact: true })
      .first()
      .click({ timeout: 10_000 })
      .catch(() => {})
    await openStressConversation(page, run.main.id, run.main.title)
  }
}

/**
 * The tab keys and widths of a project page (`src/desktop/issues/ui/tab-keys.ts`,
 * `model/tab-width.ts`): ⌘L in a browser tab selects its address; ⌘T opens a
 * New tab from any tab, with the caret in its field; an address typed there
 * turns that tab into a browser tab in its place, and a tile turns it into
 * Tasks. Every tab is one width, and closing one never widens the rest.
 */
async function projectTabKeys(run, { front, frontIs, tabIds, tab }, failures) {
  const page = run.page
  const address = page.locator(
    `${css.projectPage} .project-tab-body .workspace-browser:not([hidden]) input[aria-label="Web address"]`,
  )
  const field = page.locator(
    `${css.projectPage} .project-new-tab-field input, ${css.projectPage} input.project-new-tab-field`,
  )
  const browser = await front()
  if (!(await address.count())) {
    failures.push("the browser tab in front shows no address bar")
    return
  }
  await address.fill("example.test")
  await tab(browser).focus()
  await page.keyboard.press(keys.focusAddress)
  const selected = await waitFor(
    () =>
      address.evaluate(
        (input) =>
          document.activeElement === input &&
          input.value.length > 0 &&
          input.selectionStart === 0 &&
          input.selectionEnd === input.value.length,
      ),
    5_000,
  )
  if (!selected) failures.push("⌘L in a browser tab did not select its address")
  await page.keyboard.press(keys.escape)
  const before = await tabIds()
  await page.keyboard.press(keys.newTab)
  const opened = await frontIs((at) => at?.startsWith("new:") ?? false)
  if (!opened)
    failures.push(`⌘T in a browser tab fronted ${await front()}, not a New tab`)
  const typing = await waitFor(
    () => field.first().evaluate((input) => document.activeElement === input),
    5_000,
  )
  if (!typing) failures.push("a New tab opened with ⌘T left the caret off its field")
  const ring = await field
    .first()
    .evaluate((input) => {
      const frame = input.closest("[data-slot=search-field]") ?? input
      const style = getComputedStyle(frame)
      return style.outlineStyle === "none" ? "0px" : style.outlineWidth
    })
    .catch(() => null)
  if (ring !== "0px") failures.push(`a New tab's field opened with a ${ring} focus ring`)
  await projectShot(run, "new-tab-key")
  const fresh = await front()
  await page.keyboard.type("example.com")
  const offered = await page
    .getByRole("option", { name: /Open example\.com/ })
    .waitFor({ timeout: 5_000 })
    .then(() => true)
    .catch(() => false)
  if (!offered) failures.push("typing an address in a New tab offered no Open row")
  await tab("lead").click()
  await frontIs("lead")
  await tab(fresh).click()
  await frontIs(fresh)
  const kept = await page.locator(".project-new-tab-field input").inputValue()
  if (kept !== "example.com")
    failures.push(`leaving a New tab and coming back left "${kept}" in its field`)
  await page.locator(".project-new-tab-field input").focus()
  await page.evaluate(() =>
    document.activeElement?.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Enter", isComposing: true, bubbles: true }),
    ),
  )
  await page.waitForTimeout(150)
  if ((await front()) !== fresh)
    failures.push("an IME's Enter, still composing, chose a New tab result")
  await page.keyboard.press("Enter")
  const became = await waitFor(async () => {
    const ids = await tabIds()
    const at = await front()
    return (
      !ids.includes(fresh) && at?.startsWith("web:") && ids.indexOf(at) === before.length
    )
  }, 10_000)
  if (!became)
    failures.push(
      `Enter on an address left ${JSON.stringify(await tabIds())} with ${await front()} in front`,
    )
  await tab("lead").click()
  await frontIs("lead")
  await page.keyboard.press(keys.focusAddress)
  if ((await front()) !== "lead") failures.push("⌘L on the lead tab moved the front")
  await page.keyboard.press(keys.newTab)
  if (!(await frontIs((at) => at?.startsWith("new:") ?? false)))
    failures.push(`⌘T on the lead fronted ${await front()}, not a New tab`)
  await page
    .locator(".project-new-tab-tile", { hasText: "Tasks" })
    .click()
    .catch(() => failures.push("the New tab shows no Tasks tile"))
  if (!(await frontIs("tasks"))) failures.push(`the Tasks tile fronted ${await front()}`)
  if ((await tabIds()).some((id) => id.startsWith("new:")))
    failures.push("choosing Tasks left a New tab open")
  for (let more = 0; more < 4; more += 1) await page.keyboard.press(keys.newTab)
  await page.waitForTimeout(400)
  const widths = () =>
    page
      .locator(css.projectTab)
      .evaluateAll((tabs) =>
        tabs.map((each) => Math.round(each.getBoundingClientRect().width)),
      )
  const wide = await widths()
  if (new Set(wide).size !== 1)
    failures.push(`the tabs are not one width: ${wide.join(", ")}`)
  const middle = page.locator(css.projectTab).nth(Math.floor(wide.length / 2))
  await middle.click()
  const widest = page.evaluate(
    (selector) =>
      new Promise((done) => {
        let most = 0
        const started = performance.now()
        const frame = () => {
          for (const each of document.querySelectorAll(selector))
            most = Math.max(most, each.getBoundingClientRect().width)
          if (performance.now() - started < 500) requestAnimationFrame(frame)
          else done(Math.round(most))
        }
        requestAnimationFrame(frame)
      }),
    css.projectTab,
  )
  await middle.locator(".project-tab-close").click()
  const peak = await widest
  const after = await widths()
  if (new Set(after).size !== 1 || after[0] !== wide[0] || peak > wide[0])
    failures.push(
      `closing a middle tab resized the rest: ${wide[0]} to ${after.join(", ")}, widest ${peak} on the way`,
    )
  const right = await page.locator(css.projectTab).last().boundingBox()
  await page.locator(css.projectTab).last().hover()
  await page.locator(css.projectTab).last().locator(".project-tab-close").click()
  await page.waitForTimeout(400)
  const end = await page.locator(css.projectTab).last().boundingBox()
  const rest = await widths()
  if (new Set(rest).size !== 1 || rest[0] < after[0])
    failures.push(
      `closing the rightmost tab shrank the rest: ${after[0]} to ${rest.join(", ")}`,
    )
  if (right && end && Math.abs(right.x + right.width - (end.x + end.width)) > rest.length)
    failures.push(
      `closing the rightmost tab moved the strip's end from ${Math.round(right.x + right.width)} to ${Math.round(end.x + end.width)} (widths ${after.join(", ")} then ${rest.join(", ")})`,
    )
  await projectShot(run, "tab-widths")
  await closeTabKeys(run, { front, frontIs, tabIds, tab }, failures)
  await tab(browser).click()
  await frontIs(browser)
}

async function closeTabKeys(run, { front, frontIs, tabIds, tab }, failures) {
  const page = run.page
  const panes = () => page.locator(css.pane).count()
  const paneCount = await panes()
  const fresh = async () => (await tabIds()).filter((id) => id.startsWith("new:"))
  const surface = await page
    .locator("[data-surface]")
    .first()
    .getAttribute("data-surface")
  const chords =
    surface === "browser"
      ? [
          [keys.closeTabBrowser, "⌥⌘W"],
          [keys.closeTabAppWindow, "⌘⇧W"],
        ]
      : [[keys.closeTab, "⌘W"]]
  const [closeChord, closeName] = chords[0]
  const repeatClose = () =>
    page.evaluate(
      ({ alt }) =>
        (document.activeElement ?? document.body).dispatchEvent(
          new KeyboardEvent("keydown", {
            code: "KeyW",
            key: "w",
            metaKey: true,
            altKey: alt,
            repeat: true,
            bubbles: true,
            cancelable: true,
          }),
        ),
      { alt: surface === "browser" },
    )
  for (const [chord, name] of chords) {
    const [shut] = await fresh()
    if (!shut) {
      failures.push(`no New tab was left to close with ${name}`)
      continue
    }
    await tab(shut).click()
    await frontIs(shut)
    const before = await tabIds()
    const neighbour = before[before.indexOf(shut) + 1] ?? before[before.indexOf(shut) - 1]
    await page.keyboard.press(chord)
    const closed = await waitFor(async () => {
      const ids = await tabIds()
      return !ids.includes(shut) && ids.length === before.length - 1
    }, 5_000)
    if (!closed)
      failures.push(
        `${name} on a New tab left ${JSON.stringify(await tabIds())}, from ${JSON.stringify(before)}`,
      )
    else if ((await front()) !== neighbour)
      failures.push(`${name} fronted ${await front()}, not its neighbour ${neighbour}`)
    const focused = await waitFor(
      () =>
        page.evaluate(
          () =>
            document.activeElement?.matches(
              '[role="tab"][aria-selected="true"], .project-new-tab-field input',
            ) ?? false,
        ),
      2_000,
    )
    if (!focused)
      failures.push(
        `${name} left focus on ${await page.evaluate(() => document.activeElement?.outerHTML.slice(0, 80))}, not the tab in front`,
      )
    if ((await panes()) !== paneCount)
      failures.push(`${name} on a project tab closed a pane under the page as well`)
  }
  if ((await fresh()).length === 0) {
    await page.keyboard.press(keys.newTab)
    await waitFor(async () => (await fresh()).length > 0, 5_000)
  }
  const [held] = await fresh()
  if (!held) failures.push("no New tab was left to hold a close key on")
  else {
    await tab(held).click()
    await frontIs(held)
    const before = await tabIds()
    await repeatClose()
    await page.waitForTimeout(200)
    if (JSON.stringify(await tabIds()) !== JSON.stringify(before))
      failures.push(
        `a repeat of ${closeName} closed a tab: ${JSON.stringify(await tabIds())}`,
      )
    if ((await panes()) !== paneCount)
      failures.push(`a repeat of ${closeName} closed a pane under the page`)
  }
  await tab("lead").click()
  await frontIs("lead")
  const kept = await tabIds()
  const leadPanes = await panes()
  if (surface === "browser") await page.keyboard.press(closeChord)
  else await repeatClose()
  await page.waitForTimeout(200)
  const onLead = surface === "browser" ? closeName : `a repeat of ${closeName}`
  if (JSON.stringify(await tabIds()) !== JSON.stringify(kept))
    failures.push(
      `${onLead} on the lead changed the tabs to ${JSON.stringify(await tabIds())}`,
    )
  if ((await front()) !== "lead")
    failures.push(`${onLead} on the lead fronted ${await front()}`)
  if ((await panes()) !== leadPanes)
    failures.push(`${onLead} on the lead left ${await panes()} panes, not ${leadPanes}`)
  for (const id of await fresh()) {
    await tab(id).click()
    await frontIs(id)
    await page.keyboard.press(closeChord)
    await waitFor(async () => !(await tabIds()).includes(id), 5_000)
  }
  if ((await fresh()).length > 0)
    failures.push(`${closeName} left New tabs open: ${JSON.stringify(await fresh())}`)
}

async function browserTabCards(run, { front, frontIs, tab }, failures) {
  const page = run.page
  const browser = await front()
  await page.evaluate(() => {
    const pages = new Map()
    const shots = []
    const hostOf = (url) => {
      try {
        return new URL(url).hostname
      } catch {
        return url
      }
    }
    const picture = (url) => {
      const canvas = document.createElement("canvas")
      canvas.width = 480
      canvas.height = 300
      const pen = canvas.getContext("2d")
      let hue = 0
      for (const letter of url) hue = (hue * 31 + letter.charCodeAt(0)) % 360
      pen.fillStyle = `hsl(${hue} 60% 88%)`
      pen.fillRect(0, 0, 480, 300)
      pen.fillStyle = `hsl(${hue} 50% 30%)`
      pen.fillRect(32, 32, 260, 28)
      pen.fillRect(32, 84, 416, 12)
      pen.fillRect(32, 108, 380, 12)
      pen.fillRect(32, 132, 400, 12)
      pen.font = "bold 40px sans-serif"
      pen.fillText(hostOf(url), 32, 230)
      return canvas.toDataURL("image/png")
    }
    const answer = (each, snapshot = null) => ({
      url: each.url,
      favicon: null,
      faviconSettled: true,
      title: each.url ? `Page at ${hostOf(each.url)}` : null,
      audible: each.audible,
      snapshot,
      canGoBack: false,
      canGoForward: false,
    })
    window.__fakeBrowserShots = shots
    window.__fakeBrowserSet = (host, patch) => {
      for (const each of pages.values())
        if (hostOf(each.url) === host) Object.assign(each, patch)
    }
    window.__fakeBrowser = (key, action) => {
      const each = pages.get(key) ?? { url: "", audible: false }
      pages.set(key, each)
      switch (action.kind) {
        case "show":
        case "navigate":
          each.url = action.url
          return Promise.resolve(answer(each))
        case "snapshot":
          shots.push(each.url)
          return Promise.resolve(answer(each, picture(each.url)))
        case "close":
          pages.delete(key)
          return Promise.resolve(null)
        case "place":
          return Promise.resolve(null)
        default:
          return Promise.resolve(answer(each))
      }
    }
  })
  const card = page.locator(".project-tab-card")
  const field = page.locator(".project-new-tab-field input")
  const visit = async (address) => {
    await page.keyboard.press(keys.newTab)
    await frontIs((at) => at?.startsWith("new:") ?? false)
    await field.waitFor({ timeout: 5_000 })
    await field.fill(address)
    await page.getByRole("option", { name: new RegExp(`Open ${address}`) }).waitFor({
      timeout: 5_000,
    })
    await page.keyboard.press("Enter")
    await frontIs((at) => at?.startsWith("web:") && at !== browser)
    return front()
  }
  const pictured = (host) =>
    waitFor(
      () =>
        page.evaluate(
          (want) => window.__fakeBrowserShots.some((url) => url.includes(want)),
          host,
        ),
      8_000,
    )
  try {
    const alpha = await visit("alpha.test")
    if (!(await pictured("alpha.test")))
      failures.push("a browser tab in front was never pictured")
    const beta = await visit("beta.test")
    if (beta === alpha) failures.push("a second address reused the first browser tab")
    const named = await waitFor(
      async () =>
        (await tab(alpha).locator(".project-tab-label").textContent()) ===
        "Page at alpha.test",
      5_000,
    )
    if (!named)
      failures.push(
        `a browser tab reads "${await tab(alpha).locator(".project-tab-label").textContent()}", not its page's title`,
      )
    await page.evaluate(() => {
      const seen = { least: 1, frames: 0, running: true }
      window.__cardOpacity = seen
      const sample = () => {
        if (!seen.running) return
        const surface = document.querySelector(".project-tab-card")
        if (surface && getComputedStyle(surface).visibility === "visible") {
          seen.frames += 1
          let product = 1
          for (
            let at = surface;
            at && at !== document.documentElement;
            at = at.parentElement
          )
            product *= Number(getComputedStyle(at).opacity)
          seen.least = Math.min(seen.least, product)
        }
        requestAnimationFrame(sample)
      }
      requestAnimationFrame(sample)
    })
    await tab(alpha).hover()
    await page.waitForTimeout(200)
    if (await card.count()) failures.push("a tab card opened before its delay")
    const opened = await card
      .waitFor({ timeout: 3_000 })
      .then(() => true)
      .catch(() => false)
    if (!opened) failures.push("resting on a browser tab behind the front opened no card")
    else {
      const shown = await card.evaluate((each) => ({
        title: each.querySelector(".project-tab-card-title")?.textContent,
        host: each.querySelector(".project-tab-card-host")?.textContent,
        picture:
          each.querySelector(".project-tab-card-picture")?.getAttribute("src") ?? "",
        describes: document
          .querySelector(`[aria-describedby="${each.id}"]`)
          ?.getAttribute("data-tab"),
      }))
      if (shown.title !== "Page at alpha.test")
        failures.push(`a tab card is titled "${shown.title}"`)
      if (!shown.host?.includes("alpha.test"))
        failures.push(`a tab card names the host "${shown.host}"`)
      if (!shown.picture.startsWith("data:image/png"))
        failures.push("a tab card shows no picture of its page")
      if (shown.describes !== alpha)
        failures.push(`a tab card describes ${shown.describes}, not its tab`)
      const covered = await page
        .locator(".workspace-browser:not([hidden]) .workspace-browser-cover")
        .waitFor({ timeout: 3_000 })
        .then(() => true)
        .catch(() => false)
      if (!covered)
        failures.push("the front page under a tab card shows no picture of itself")
      const entrance = await page.evaluate(() => {
        window.__cardOpacity.running = false
        return window.__cardOpacity
      })
      if (!entrance.frames || entrance.least < 0.999)
        failures.push(
          `a tab card's surface was drawn at opacity ${entrance.least.toFixed(2)} over ${entrance.frames} frames of its entrance`,
        )
      await projectShot(run, "tab-card")
    }
    await page.locator(".issues-side-head").hover()
    if (!(await waitFor(async () => (await card.count()) === 0, 2_000)))
      failures.push("a tab card stayed after the pointer left its tab")
    if (
      !(await waitFor(
        async () =>
          (await page
            .locator(".workspace-browser:not([hidden]) .workspace-browser-cover")
            .count()) === 0,
        2_000,
      ))
    )
      failures.push("the front page kept its picture after the card closed")
    await tab(beta).hover()
    await page.waitForTimeout(900)
    if (await card.count()) failures.push("resting on the front tab opened a card")
    await page.locator(".issues-side-head").hover()
    await page.evaluate(() => window.__fakeBrowserSet("alpha.test", { audible: true }))
    const sounding = await tab(alpha)
      .locator(".project-tab-sound")
      .waitFor({ timeout: 5_000 })
      .then(() => true)
      .catch(() => false)
    if (!sounding) failures.push("a hidden page playing sound put no speaker on its tab")
    else await projectShot(run, "tab-sound")
    await page.evaluate(() =>
      window.__fakeBrowserSet("alpha.test", {
        url: "https://gamma.test/",
        audible: false,
      }),
    )
    const moved = await waitFor(
      async () =>
        (await tab(alpha).locator(".project-tab-label").textContent()) ===
          "Page at gamma.test" &&
        (await tab(alpha).locator(".project-tab-sound").count()) === 0,
      5_000,
    )
    if (!moved) failures.push("a hidden page that moved kept its old title or speaker")
    await tab(alpha).hover()
    if (
      await card.waitFor({ timeout: 3_000 }).then(
        () => true,
        () => false,
      )
    ) {
      const stale = await card.evaluate((each) => ({
        host: each.querySelector(".project-tab-card-host")?.textContent ?? "",
        picture: each.querySelector(".project-tab-card-picture") !== null,
      }))
      if (!stale.host.includes("gamma.test"))
        failures.push(`a moved page's card names "${stale.host}"`)
      if (stale.picture) failures.push("a moved page's card kept the old page's picture")
    } else failures.push("a moved page's tab opened no card")
    await tab(alpha).locator(".project-tab-close").click()
    if (!(await waitFor(async () => (await card.count()) === 0, 2_000)))
      failures.push("closing a tab left its card open")
    await tab(beta).hover()
    await tab(beta).locator(".project-tab-close").click()
  } catch (cause) {
    failures.push(`browser tab cards: ${cause?.message ?? cause}`)
  } finally {
    await page.evaluate(() => {
      delete window.__fakeBrowser
      delete window.__fakeBrowserSet
      delete window.__fakeBrowserShots
    })
    await tab(browser)
      .click()
      .catch(() => {})
    await frontIs(browser)
  }
}
