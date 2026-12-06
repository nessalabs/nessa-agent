import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { randomUUID } from "node:crypto"
import { join } from "node:path"
import { waitFor } from "../lib/gateway-stack.mjs"
import { css } from "../lib/selectors.mjs"
import { as, groupWithPeople } from "../lib/stress-groups.mjs"
import { prompt, settled } from "../lib/stress-shared.mjs"
import { clickSharedWithYou } from "../lib/shared-with-you.mjs"
import { readWithReviews } from "../../../../scripts/conversation-smoke/reviews.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "projectShares",
  needs: ["modelProvider"],
  default: 1,
  what: "a person's project with two chats and a task in it: the person it is shared with lists none of its chats through share.chats until something is shared, only the one chat shared with them, both once the project is shared, none again once both shares stop, and none for a project that is not there; in their own window the shared project opens from Shared with you with only its Chats and Tasks tabs and no New chat, New tab or New task, its Chats tab lists both chats and opens one read only in the window's own chat view, its Tasks tab lists the task, a chat the owner archives leaves both share.chats and the Chats tab, once the shares stop the page says their access ended, and once the project is shared again its Tasks tab lists the task again",
  after: 310,
}

const sorted = (ids) => [...ids].sort()

/** A picture of `page` for the pull request, when the run keeps evidence. */
const shot = (run, page, name) =>
  run.evidence
    ? page.screenshot({
        path: join(run.evidence, `project-share-${run.engine}-${name}.png`),
      })
    : undefined

/** The window reads what is shared with its person again, as focusing it does. */
const lookAgain = (page) => page.evaluate(() => window.dispatchEvent(new Event("focus")))

const seen = (locator, timeout) =>
  locator
    .first()
    .waitFor({ timeout })
    .then(
      () => true,
      () => false,
    )

/** The shared project open from Shared with you in the person's window, or null. */
async function openProject(page, channelId, failures) {
  const entry = page.locator(".shared-with-you-entry")
  const row = page.locator(`[data-shared-row="channel:${channelId}"]`)
  const project = page.locator(`[data-shared-project="${channelId}"]`)
  let blocked = null
  const opened = await waitFor(async () => {
    blocked = null
    if (await project.isVisible()) return true
    await lookAgain(page)
    if (!(await entry.isVisible())) return false
    blocked = await clickSharedWithYou(page)
    if (blocked) return false
    await row.click({ timeout: 5_000 }).catch(() => {})
    return project.isVisible()
  }, 45_000)
  if (!opened && blocked) failures.push(blocked)
  return opened ? project : null
}

/**
 * The shared project in the person's own window: only Chats and Tasks, the
 * project's two chats listed and one opening read only in the window's own
 * chat view, the task on its board, and none of the owner's controls.
 */
async function projectInWindow(run, other, channelId, chats, issue, failures) {
  const page = other.page
  const project = await openProject(page, channelId, failures)
  if (!project) {
    failures.push(
      "the shared project does not open from Shared with you in the person's window",
    )
    await shot(run, page, "no-project")
    return null
  }
  if ((await project.getAttribute("data-access")) !== "read")
    failures.push("the project shared to read does not open at read")
  const tabs = await project
    .locator('[role="tab"]')
    .evaluateAll((all) => all.map((tab) => tab.getAttribute("data-tab")))
  if (JSON.stringify(tabs) !== JSON.stringify(["chats", "tasks"]))
    failures.push(
      `the shared project offers the tabs ${JSON.stringify(tabs)}, not Chats and Tasks`,
    )
  for (const [what, found] of [
    ["New tab", project.locator(".project-tabs-add")],
    ["New chat", project.locator(".project-chats-new")],
  ])
    if (await found.count()) failures.push(`the shared project offers ${what}`)
  const listed = await waitFor(async () => {
    for (const chat of chats)
      if ((await project.locator(`[data-chat="${chat}"]`).count()) === 0) {
        await lookAgain(page)
        return false
      }
    return true
  }, 45_000)
  if (!listed)
    failures.push("the shared project's Chats tab does not list both of its chats")
  await shot(run, page, "chats")

  await project.locator('[data-tab="tasks"]').click()
  if (!(await seen(project.locator(`[id="issue-row-${issue}"]`), 30_000)))
    failures.push("the shared project's Tasks tab does not list its task")
  if (await project.locator(".issues-new-button").count())
    failures.push("the shared project offers New task")
  await shot(run, page, "tasks")

  await project.locator('[data-tab="chats"]').click()
  await project.locator(`[data-chat="${chats[0]}"]`).click({ timeout: 15_000 })
  const reading = page.locator(
    `${css.focusedPane} .workspace-conversation[data-viewer="read"]`,
  )
  if (!(await seen(reading, 30_000)))
    failures.push(
      "a chat of the shared project does not open read only in the window's own chat view",
    )
  else if (await page.locator("[data-shared-with-you]").isVisible())
    failures.push("opening a chat of the shared project leaves Shared with you over it")
  await shot(run, page, "chat")
  const again = await openProject(page, channelId, failures)
  if (!again) {
    failures.push(
      "the shared project does not open again from Shared with you after one of its chats",
    )
    await shot(run, page, "no-project-again")
  }
  return again
}
const same = (left, right) =>
  JSON.stringify(sorted(left)) === JSON.stringify(sorted(right))

/**
 * projectShare: the first person makes a project of their own, talks in two
 * chats in it, opens a task on it, and archives one chat while it is shared.
 * The second person asks share.chats for that project at each step: with
 * nothing shared, with one chat shared, with the project shared, after the
 * archive, after both shares stop, once the project is shared again, and for
 * a project id nobody has. While the project is shared, their own window opens it from Shared
 * with you and walks its Chats and Tasks tabs.
 */
export default async function projectShareStep(run, step, failures) {
  const group = await groupWithPeople(run, step, "ps")
  let other
  try {
    const [owner, reader] = group.people
    const tag = randomUUID()
    const model = (await readWithReviews(run.client, run.main.id)).runtime?.model
    const project = await owner.client.channels.create({
      requestId: `${tag}-project`,
      name: `stress project share ${step.index} s${run.knobs.seed}`,
      agent: run.stack.agent,
      model,
      coordinator: false,
    })
    const chats = []
    for (const name of ["first", "second"]) {
      const conversationId = randomUUID()
      await owner.client.conversation.create({
        conversationId,
        agent: run.stack.agent,
        channelId: project.channelId,
      })
      const opening = prompt(run, STRESS.reply, step, ` project share ${name}`)
      await owner.client.conversation.submit(
        owner.client.conversation.prepare(conversationId, opening),
      )
      await settled(
        as(run, owner),
        conversationId,
        new Set(),
        opening,
        "completed",
        failures,
      )
      if (failures.length) return
      chats.push(conversationId)
    }
    const { issueId: issue } = await owner.client.issues.create({
      projectId: project.channelId,
      title: `Project share task ${tag}`,
      description: "What should be true: the shared project lists it.",
    })
    const person = { kind: "person", id: reader.principalId }
    const listed = async () =>
      (await reader.client.shares.chats(project.channelId)).chats.map(
        (chat) => chat.conversationId,
      )
    const expect = async (want, why) => {
      const seen = await listed()
      if (!same(seen, want))
        failures.push(
          `${why}: share.chats listed ${JSON.stringify(seen)}, not ${JSON.stringify(want)}`,
        )
    }

    const own = await owner.client.shares.chats(project.channelId)
    if (
      !same(
        own.chats.map((chat) => chat.conversationId),
        chats,
      ) ||
      !own.complete
    )
      failures.push(`the owner's share.chats answered ${JSON.stringify(own)}`)
    await expect([], "nothing is shared")

    const chatShare = { kind: "conversation", id: chats[0] }
    await owner.client.shares.grant({
      requestId: `${tag}-chat`,
      resource: chatShare,
      subject: person,
      access: "read",
    })
    await expect([chats[0]], "one chat of the project is shared")

    const projectShare = { kind: "channel", id: project.channelId }
    await owner.client.shares.grant({
      requestId: `${tag}-channel`,
      resource: projectShare,
      subject: person,
      access: "read",
    })
    await expect(chats, "the project is shared")
    const page = await reader.client.shares.chats(project.channelId)
    if (page.chats.some((chat) => chat.channelId !== project.channelId))
      failures.push("share.chats answered a row outside the project")

    other = await run.windowAs(reader.secret)
    const shown = await projectInWindow(
      run,
      other,
      project.channelId,
      chats,
      issue,
      failures,
    )

    await owner.client.conversation.archive(chats[1])
    await expect([chats[0]], "the owner archived a chat of the project")
    if (shown) {
      const gone = await waitFor(async () => {
        if ((await shown.locator(`[data-chat="${chats[1]}"]`).count()) === 0) return true
        await lookAgain(other.page)
        return false
      }, 45_000)
      if (!gone)
        failures.push(
          "the shared project's Chats tab still lists a chat the owner archived",
        )
      await shot(run, other.page, "archived")
    }

    let tabWidth = 0
    if (shown) {
      await shown.locator('[data-tab="tasks"]').click()
      tabWidth = (await shown.locator('[data-tab="tasks"]').boundingBox())?.width ?? 0
    }
    await owner.client.shares.revoke({
      requestId: `${tag}-stop-channel`,
      resource: projectShare,
      subject: person,
    })
    await owner.client.shares.revoke({
      requestId: `${tag}-stop-chat`,
      resource: chatShare,
      subject: person,
    })
    await expect([], "both shares stopped")
    if (shown) {
      await owner.client.issues.comment({ issue, body: "After the share stopped." })
      if (!(await seen(shown.locator('.issues-view[data-phase="ended"]'), 30_000)))
        failures.push(
          "the shared project's open Tasks tab does not close its board on the first change after the shares stop",
        )
      await lookAgain(other.page)
      if (!(await seen(other.page.locator(".shared-ended[data-shared-ended]"), 30_000))) {
        failures.push(
          "the shared project's page does not say their access ended once the shares stop",
        )
        await shot(run, other.page, "not-ended")
      } else await shot(run, other.page, "ended")
    }

    await owner.client.shares.grant({
      requestId: `${tag}-channel-again`,
      resource: projectShare,
      subject: person,
      access: "read",
    })
    await expect([chats[0]], "the project is shared again")
    if (shown) {
      const back = other.page.locator(`[data-shared-project="${project.channelId}"]`)
      const task = back.locator(`[id="issue-row-${issue}"]`)
      const listed = await waitFor(async () => {
        if (await task.isVisible()) return true
        await lookAgain(other.page)
        if (await back.isVisible()) await back.locator('[data-tab="tasks"]').click()
        return false
      }, 45_000)
      if (!listed) {
        failures.push(
          "the shared project's Tasks tab does not list its task again once the project is shared again",
        )
        await shot(run, other.page, "not-back")
      } else {
        if (await back.locator(".issues-notice").count())
          failures.push(
            `the shared project's Tasks tab still says ${JSON.stringify(await back.locator(".issues-notice").first().textContent())} once the project is shared again`,
          )
        const width = (await back.locator('[data-tab="tasks"]').boundingBox())?.width ?? 0
        if (Math.abs(width - tabWidth) > 1)
          failures.push(
            `the shared project's tabs come back ${Math.round(width)} px wide once the project is shared again, not ${Math.round(tabWidth)} px as before`,
          )
        await shot(run, other.page, "back")
      }
    }

    const nowhere = await reader.client.shares.chats("ch_aaaaaaaaaa")
    if (nowhere.chats.length !== 0 || !nowhere.complete)
      failures.push(`a project nobody has answered ${JSON.stringify(nowhere)}`)
  } finally {
    await other?.close().catch(() => {})
    await group.close()
  }
}
