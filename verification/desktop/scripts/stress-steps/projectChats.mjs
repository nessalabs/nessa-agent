import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { css, keys } from "../lib/selectors.mjs"
import { join } from "node:path"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { projectChatWitness } from "../lib/stress-project-chats.mjs"
import { randomUUID } from "node:crypto"
import { waitFor } from "../lib/gateway-stack.mjs"
import { makeChannel, prompt, settled } from "../lib/stress-shared.mjs"
import { chooseLayout, openProjectTab } from "../lib/stress-shared/issues.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "projectChats",
  default: 1,
  what: "times a project's Chats tab is walked in the Issues layout: + Chats lists the project's chats under a heading with no count, a click peeks at one over the list with a composer and J steps the peek, Escape closes it, Open as a tab puts the chat in the Chats tab's place, a ⌘-click opens a tab right of Chats behind it, and Name, A to Z sorts Earlier",
  shuffled: 420,
}

/**
 * The Chats tab of a project page (docs/state/services/desktop/workspace/
 * project-chats.md): + Chats lists the project's chats with no count; a
 * click peeks at one over the list, live, and J steps the peek; Escape
 * closes it; the expand button opens it in the Chats tab's place; a
 * ⌘-click opens a tab right of Chats, behind it; and the sort reorders the
 * list. The tab strip names no project.
 */
export default async function projectChatsStep(run, step, failures) {
  const page = run.page
  const made = await makeChannel(run, failures, {
    name: `stress-chats-r${step.index ?? 0}-s${run.knobs.seed}`,
  })
  if (!made) return
  const chats = new Map()
  for (const word of ["Beta", "Alpha"]) {
    const id = randomUUID()
    run.checked.push(id)
    await run.client.conversation.create({
      conversationId: id,
      agent: run.stack.agent,
      channelId: made.channelId,
    })
    const said = prompt(run, STRESS.reply, step, ` ${word}`)
    await run.client.conversation.submit(run.client.conversation.prepare(id, said))
    await settled(run, id, new Set(), said, "completed", failures)
    chats.set(id, said)
  }
  if (failures.length) return
  await chooseLayout(page, "Issues")
  try {
    await page.locator(".issues-side").waitFor({ timeout: 15_000 })
    const projectSelector = `${css.projectPage}[data-project="${made.channelId}"]`
    const project = page.locator(projectSelector)
    const tabs = project.locator(css.projectTab)
    const tabIds = () =>
      tabs.evaluateAll((tabs) => tabs.map((each) => each.getAttribute("data-tab")))
    const front = () =>
      project
        .locator(`${css.projectTab}[aria-selected="true"]`)
        .getAttribute("data-tab", { timeout: 2_000 })
        .catch(() => null)
    const frontIs = (want) => waitFor(async () => (await front()) === want, 10_000)
    await page
      .locator(css.issuesProjectRow, {
        has: page.getByText(made.name, { exact: true }),
      })
      .click({ timeout: 10_000 })
    await project.waitFor({ timeout: 10_000 })
    if (await page.locator(".project-tabs-name").count())
      failures.push("the tab strip still names the project")
    await openProjectTab(page, "Chats")
    if (!(await frontIs("chats"))) failures.push(`+ Chats left ${await front()} in front`)
    const rows = project.locator(".project-chats-row")
    const listed = await waitFor(async () => (await rows.count()) >= 2, 15_000)
    if (!listed) {
      failures.push(`the Chats tab lists ${await rows.count()} chats, not the 2 made`)
      return
    }
    const heading = await project.locator(".project-chats-title").innerText()
    if (heading.trim() !== "Chats")
      failures.push(`the Chats heading reads ${JSON.stringify(heading)}, not "Chats"`)
    await projectChatsShot(run, "list")
    const earlier = project.locator(
      '.project-chats-group[data-group="earlier"] .project-chats-row',
    )
    await earlier.first().click()
    const peek = project.locator(".project-peek")
    const peeked = await peek
      .waitFor({ timeout: 10_000 })
      .then(() => true)
      .catch(() => false)
    if (!peeked) {
      failures.push("a click on a chat did not peek at it")
      return
    }
    if ((await front()) !== "chats")
      failures.push(`a peek moved the front to ${await front()}`)
    await page
      .locator(`.project-peek-chat ${css.field}`)
      .first()
      .waitFor({ timeout: 10_000 })
      .catch(() => failures.push("the peek shows no composer to reply in"))
    await projectChatsShot(run, "peek")
    const first = await peek.getAttribute("data-peek")
    await peek.focus()
    await page.keyboard.press("j")
    const stepped = await waitFor(
      async () => (await peek.getAttribute("data-peek").catch(() => null)) !== first,
      10_000,
    )
    if (!stepped) failures.push("J in the peek did not step to the next chat")
    await page.keyboard.press(keys.escape)
    const shut = await peek
      .waitFor({ state: "detached", timeout: 10_000 })
      .then(() => true)
      .catch(() => false)
    if (!shut) failures.push("Escape did not close the peek")
    if ((await front()) !== "chats")
      failures.push(`closing the peek left ${await front()} in front`)
    const opening = await earlier.first().getAttribute("data-chat", { timeout: 10_000 })
    const said = chats.get(opening)
    if (said === undefined) {
      failures.push(`the chat picked for expansion was not made by this step: ${opening}`)
      return
    }
    await earlier.and(project.locator(`[data-chat="${opening}"]`)).click()
    const openedTab = `chat:${opening}`
    const target = { projectSelector, openedTab, said, css }
    const watch = await page.evaluateHandle(projectChatWitness, {
      ...target,
      arm: true,
    })
    let layout
    let exposed
    try {
      await project
        .locator(`.project-peek[data-peek="${opening}"]`)
        .getByRole("button", { name: "Open as a tab", exact: true })
        .click({ timeout: 10_000 })
      const deadline = performance.now() + 10_000
      layout = await page.waitForFunction((watch) => watch.sample, watch, {
        timeout: 10_000,
      })
      const geometry = await layout.evaluate((sample) => sample.failures)
      failures.push(...geometry)
      if (!geometry.length) {
        const remaining = deadline - performance.now()
        if (remaining > 0)
          exposed = await page.waitForFunction((watch) => watch.exposure, watch, {
            timeout: remaining,
          })
        if (exposed)
          failures.push(...(await exposed.evaluate((sample) => sample.failures)))
        else
          failures.push(
            `the transcript for ${openedTab} did not expose its fixture message`,
          )
      }
    } catch (error) {
      if (error.name !== "TimeoutError") throw error
      failures.push(
        layout
          ? `the transcript for ${openedTab} did not expose its fixture message`
          : `Open as a tab did not render the transcript for ${openedTab} in its focused pane (front: ${await front()})`,
      )
    } finally {
      try {
        await watch.evaluate((observation) => observation.stop())
      } finally {
        await Promise.all([exposed?.dispose(), layout?.dispose(), watch.dispose()])
      }
    }
    const opened = await tabIds()
    if (opened.includes("chats"))
      failures.push(`opening a chat kept the Chats tab: ${JSON.stringify(opened)}`)
    if (!opened.includes(openedTab))
      failures.push(`opening ${opening} left the tabs ${JSON.stringify(opened)}`)
    await openProjectTab(page, "Chats")
    await frontIs("chats")
    const behindId = await page
      .locator(".project-chats-row")
      .evaluateAll(
        (all, skip) =>
          all
            .map((each) => each.getAttribute("data-chat"))
            .find((id) => id && id !== skip) ?? null,
        opening,
      )
    if (behindId) {
      await page
        .locator(`.project-chats-row[data-chat="${behindId}"]`)
        .click({ modifiers: ["ControlOrMeta"] })
      const placed = await waitFor(async () => {
        const ids = await tabIds()
        return ids[ids.indexOf("chats") + 1] === `chat:${behindId}`
      }, 10_000)
      if (!placed)
        failures.push(
          `a ⌘-clicked chat did not open right of Chats: ${JSON.stringify(await tabIds())}`,
        )
      if ((await front()) !== "chats")
        failures.push(`a ⌘-clicked chat brought ${await front()} to the front`)
    }
    await page.getByRole("button", { name: /^Sort chats/ }).click()
    await page.getByRole("menuitemradio", { name: "Name, A to Z" }).click()
    const sorted = await waitFor(async () => {
      const titles = await earlier.evaluateAll((all) =>
        all.map(
          (each) =>
            each.querySelector(".desktop-list-row-label")?.textContent?.trim() ?? "",
        ),
      )
      const want = [...titles].sort((a, b) =>
        a.localeCompare(b, undefined, { sensitivity: "base" }),
      )
      return titles.length > 0 && titles.every((title, at) => title === want[at])
    }, 10_000)
    if (!sorted) failures.push("Name, A to Z did not sort the Earlier chats")
    await projectChatsShot(run, "sorted")
    await page.locator(`${css.projectTab}[data-tab="chat:${opening}"]`).click()
    await frontIs(`chat:${opening}`)
    const tabsBefore = JSON.stringify(await tabIds())
    const paneCount = () => page.locator(".project-chat [data-pane-key]").count()
    await page
      .locator(".project-chat")
      .getByRole("button", { name: /^Pane Actions/ })
      .first()
      .click()
    await page.getByRole("menuitem", { name: /^Open Beside/ }).click()
    await page.keyboard.type(run.main.title)
    await page
      .getByRole("dialog")
      .last()
      .getByText(run.main.title, { exact: true })
      .first()
      .waitFor({ timeout: 10_000 })
    await page.keyboard.press("Enter")
    const split = await waitFor(async () => (await paneCount()) === 2, 10_000)
    if (!split)
      failures.push("Open Beside did not open another project's chat beside the tab")
    for (const at of [0, 1, 0]) {
      await page
        .locator(".project-chat [data-pane-key]")
        .nth(at)
        .click({
          position: { x: 40, y: 200 },
        })
      await page.waitForTimeout(150)
      if ((await front()) !== `chat:${opening}`)
        failures.push(`focusing a pane beside moved the front to ${await front()}`)
      if (JSON.stringify(await tabIds()) !== tabsBefore)
        failures.push(
          `focusing a pane beside changed the tabs: ${tabsBefore} -> ${JSON.stringify(await tabIds())}`,
        )
    }
    await projectChatsShot(run, "split")
  } finally {
    if (await page.locator(".project-peek").count())
      await page.keyboard.press(keys.escape)
    await chooseLayout(page, "Three columns")
    await page
      .locator(`${css.sidebar} nav`)
      .getByText("Conversations", { exact: true })
      .first()
      .click({ timeout: 10_000 })
      .catch(() => {})
    const closers = page.getByRole("button", { name: /^Close Pane/ })
    for (let left = 4; left > 0 && (await closers.count()) > 1; left -= 1)
      await closers.last().click({ timeout: 10_000 })
    await openStressConversation(page, run.main.id, run.main.title)
  }
}

async function projectChatsShot(run, name) {
  if (!run.evidence) return
  await run.page.waitForTimeout(300)
  await run.page.screenshot({ path: join(run.evidence, `project-chats-${name}.png`) })
}
