import { join } from "node:path"
import { readWithReviews } from "../../../../scripts/conversation-smoke/reviews.mjs"
import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { composerControls, css, keys } from "../lib/selectors.mjs"
import {
  openStressConversation,
  selectedStressConversation,
} from "../lib/stress-conversation.mjs"
import { as, groupWithPeople, refusal } from "../lib/stress-groups.mjs"
import { expectShown, prompt, settled } from "../lib/stress-shared.mjs"
import { clickSharedWithYou } from "../lib/shared-with-you.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "resourceShareUses",
  needs: ["modelProvider"],
  default: 1,
  what: "a chat the window's person starts from its composer and shares from its ⋯ menu's Share… with a second person of the organization (the picker lists only the organization's people and teams), who finds it under Shared with you in their own window: shared to read, it shows Read only; shared to comment, their comment from that window is kept beside the chat, shown in the owner's window under the name the registry holds for them and in their own as You, never their id, and never handed to the agent, and their send is refused; shared to use, they drive the chat from their window when its agent runs on an API key (and are refused on a subscription), and the owner's window shows their turn; stopped, their next send is refused and their window says their access ended; and a passed end time refuses their next send",
  after: 311,
}

/**
 * resourceShareUse: the window's person starts a chat from its composer and
 * shares it from the chat's ⋯ menu with a second person, who opens it in
 * their own window, signed in with their own credential, under Shared with
 * you. What each can do there is the gateway's, so each step is checked in
 * both windows and in the gateway's view.
 */
/** A picture of `page` for the pull request, when the run keeps evidence. */
const shot = (run, page, name) =>
  run.evidence
    ? page.screenshot({ path: join(run.evidence, `share-${run.engine}-${name}.png`) })
    : undefined

/** The owner's window shares the chat from its row's menu: Share…, the person, the access. */
export async function shareFromWindow(
  run,
  page,
  conversationId,
  principalId,
  access,
  failures,
  offered = `person:${principalId}`,
) {
  const row = page.locator(`[data-session-row="${conversationId}"]`).first()
  const dialog = page.locator(".shares-dialog")
  const opened = await waitFor(async () => {
    await row.click({ button: "right", timeout: 15_000 })
    await page
      .locator("[data-share-people]")
      .click({ timeout: 3_000 })
      .catch(() => page.keyboard.press("Escape"))
    return dialog.waitFor({ timeout: 2_000 }).then(
      () => true,
      () => false,
    )
  }, 30_000)
  if (!opened) {
    failures.push("the chat's menu does not open Share…")
    return false
  }
  await dialog.locator("[data-share-find]").fill(principalId)
  const offer = dialog.locator(`[data-share-offer="${offered}"]`)
  if (
    !(await offer.waitFor({ timeout: 15_000 }).then(
      () => true,
      () => false,
    ))
  ) {
    failures.push("Share… did not offer the person of the organization")
    await page.keyboard.press("Escape")
    return false
  }
  await offer.dispatchEvent("mousedown")
  await dialog.locator("[data-share-access-field]").click()
  await page.locator(`[role="menuitemradio"][data-access="${access}"]`).click()
  await shot(run, page, "dialog")
  await dialog.getByRole("button", { name: "Share", exact: true }).click()
  const closed = await dialog.waitFor({ state: "detached", timeout: 15_000 }).then(
    () => true,
    () => false,
  )
  if (!closed) failures.push(`Share… with ${access} did not land and close`)
  return closed
}

/** The second person's window reads what is shared with them again, as focusing it does. */
const lookAgain = (page) => page.evaluate(() => window.dispatchEvent(new Event("focus")))

/**
 * The shared chat open in the second person's window, at `access`: opened
 * from Shared with you into the workspace's own chat view, the one the
 * person's own chats open in, never a second copy of it.
 */
async function openShared(run, page, conversationId, access, failures) {
  await lookAgain(page)
  const entry = page.locator(".shared-with-you-entry")
  if (
    !(await entry.waitFor({ timeout: 30_000 }).then(
      () => true,
      () => false,
    ))
  ) {
    failures.push(
      "the person a chat was shared with has no Shared with you in their window",
    )
    await shot(run, page, "no-shared")
    return null
  }
  const chat = page.locator(`${css.focusedPane} .workspace-conversation`)
  const at = page.locator(
    `${css.focusedPane} .workspace-conversation[data-viewer="${access}"]`,
  )
  const list = page.locator("[data-shared-with-you]")
  let blocked = null
  const shown = await waitFor(async () => {
    blocked = null
    if ((await at.count()) > 0 && !(await list.isVisible())) return true
    await lookAgain(page)
    blocked = await clickSharedWithYou(page)
    if (blocked) return false
    await page
      .locator(`[data-shared-row="conversation:${conversationId}"]`)
      .click({ timeout: 5_000 })
      .catch(() => {})
    return (await at.count()) > 0 && !(await list.isVisible())
  }, 30_000)
  if (!shown) {
    if (blocked) failures.push(blocked)
    failures.push(
      `the shared chat does not open in the other window's own chat view as ${access}`,
    )
    return null
  }
  return chat
}

/** What only a chat's owner is offered, none of which the person it is shared with may see. */
async function offersNoOwnerSteps(page, chat, failures, access) {
  const pane = page.locator(css.focusedPane)
  for (const [what, found] of [
    ["the pane's ⋯ menu", pane.locator(css.paneActions)],
    ["Stop", chat.getByRole("button", { name: "Stop", exact: true })],
    ["the model picker", chat.locator(".desktop-chip-model")],
    ["the access shield", chat.locator("[data-access-mode]")],
    ["an approval", chat.locator(".workspace-approval")],
  ])
    if (await found.count())
      failures.push(`a chat shared to ${access} offers ${what} in the other window`)
}

/** Types into the shared chat's composer and sends it, as the person does. */
async function sendFrom(chat, text) {
  await chat.locator(css.field).fill(text)
  await chat.getByRole(...composerControls.send).click({ timeout: 10_000 })
}

/**
 * An issue shared to comment, opened in the other window under Shared with
 * you: its description and comments read as Markdown, the person's comment
 * lands on the owner's board, and once the share stops their next comment
 * says their access ended.
 */
async function sharedIssue(run, step, sharee, other, failures) {
  const tag = `ru-issue-${step.index}-s${run.knobs.seed}`
  const model = (await readWithReviews(run.client, run.main.id)).runtime?.model
  const project = await run.client.channels.create({
    requestId: `${tag}-project`,
    name: `stress shared issue ${step.index} s${run.knobs.seed}`,
    agent: run.stack.agent,
    model,
    coordinator: false,
  })
  const made = await run.client.issues.create({
    projectId: project.channelId,
    title: `Shared issue ${tag}`,
    description: "What should be true:\n\n- the first\n- the second",
  })
  const issue = made.issueId
  await run.client.issues.comment({ issue, body: "Look at `the code`\n\n1. one\n2. two" })
  const resource = { kind: "issue", id: issue }
  const subject = { kind: "person", id: sharee.principalId }
  await run.client.shares.grant({
    requestId: `${tag}-comment`,
    resource,
    subject,
    access: "comment",
  })
  const page = other.page
  await lookAgain(page)
  const blocked = await clickSharedWithYou(page, 30_000)
  if (blocked) {
    failures.push(blocked)
    return
  }
  await page.locator(`[data-shared-row="issue:${issue}"]`).click({ timeout: 30_000 })
  const view = page.locator(
    `[data-shared-issue="${issue}"][data-access="comment"] .issue-detail`,
  )
  if (
    !(await view.waitFor({ timeout: 30_000 }).then(
      () => true,
      () => false,
    ))
  ) {
    failures.push("the shared issue does not open in the other window as comment")
    return
  }
  const listed = await waitFor(
    async () => (await view.locator(".issue-detail-description li").count()) === 2,
    15_000,
  )
  if (!listed) failures.push("the shared issue's description does not read as Markdown")
  const coded = await waitFor(
    async () => (await view.locator(".issue-comment-text code").count()) > 0,
    15_000,
  )
  if (!coded) failures.push("a comment on the shared issue does not read as Markdown")
  await shot(run, page, "issue")
  for (const [what, found] of [
    ["the issue's menu", view.locator("[data-issue-menu]")],
    [
      "the issue's owner and hand-off",
      view.locator(".issue-owner, [data-issue-handoff]"),
    ],
  ])
    if (await found.count())
      failures.push(`an issue shared to comment offers ${what} in the other window`)
  const comment = view.locator('textarea[aria-label="Leave a comment"]')
  const remark = `a comment on the shared issue s${run.knobs.seed}`
  await comment.fill(remark)
  await view
    .getByRole("button", { name: "Comment", exact: true })
    .click({ timeout: 10_000 })
  const landed = await waitFor(async () => {
    const read = await run.client.issues.read(issue)
    return read.entries.some((entry) => entry.body === remark)
  }, 30_000)
  if (!landed) failures.push("a comment from the other window did not land on the issue")
  const shown = await view
    .locator(".issue-comment")
    .filter({ hasText: remark })
    .waitFor({ timeout: 30_000 })
    .then(
      () => true,
      () => false,
    )
  if (!shown) failures.push("the other window does not show its comment on the issue")
  await run.client.shares.revoke({ requestId: `${tag}-stop`, resource, subject })
  await comment.fill(`${remark} again`)
  await view
    .getByRole("button", { name: "Comment", exact: true })
    .click({ timeout: 10_000 })
  const ended = await page
    .locator("[data-shared-ended]")
    .waitFor({ timeout: 10_000 })
    .then(
      () => true,
      () => false,
    )
  if (!ended)
    failures.push(
      "the other window does not say their access to the issue ended as its comment is refused",
    )
}

export default async function resourceShareUseStep(run, step, failures) {
  const group = await groupWithPeople(run, step, "ru")
  let other
  try {
    const [sharee] = group.people
    const owner = { client: run.client }
    const candidates = await owner.client.shares.candidates()
    const listed = candidates.people.map((person) => person.principalId)
    if (!group.people.every((person) => listed.includes(person.principalId)))
      failures.push("share.candidates leaves out people of the organization")
    if (!candidates.teams.some((team) => team.id === group.groupId))
      failures.push("share.candidates leaves out a team of the organization")
    const found = await owner.client.shares.candidates(sharee.principalId.toUpperCase())
    if (
      found.people.length !== 1 ||
      found.people[0]?.principalId !== sharee.principalId ||
      found.teams.length !== 0
    )
      failures.push(
        `share.candidates with a query reads more or less than its one match: ${JSON.stringify(found)}`,
      )
    const opening = prompt(run, STRESS.reply, step, " share-use opening")
    await run.page.keyboard.press(keys.newSession)
    const home = run.page.locator(`${css.focusedPane} ${css.paneHome}`)
    await home.locator(css.field).waitFor({ timeout: 15_000 })
    await home.locator(css.field).fill(opening)
    await home.getByRole(...composerControls.send).click({ timeout: 10_000 })
    const conversationId = await waitFor(
      () => selectedStressConversation(run.page, opening),
      30_000,
    )
    if (!conversationId) {
      failures.push("the window's message started no chat to share")
      return
    }
    run.checked.push(conversationId)
    const { view } = await settled(
      run,
      conversationId,
      new Set(),
      opening,
      "completed",
      failures,
    )
    if (failures.length) return
    const seen = new Set(view?.messages.map((each) => each.executionId) ?? [])
    const resource = { kind: "conversation", id: conversationId }
    const person = { kind: "person", id: sharee.principalId }
    const id = (name) => `${conversationId}-${name}`
    const sends = (text) =>
      refusal(
        sharee.client.conversation.submit(
          sharee.client.conversation.prepare(conversationId, text),
        ),
      )
    const held = async () =>
      (await owner.client.shares.list(resource)).shares.find(
        (share) =>
          share.subject.kind === "person" && share.subject.id === sharee.principalId,
      )

    if (
      !(await shareFromWindow(
        run,
        run.page,
        conversationId,
        sharee.principalId,
        "read",
        failures,
      ))
    )
      return
    if ((await held())?.access !== "read")
      failures.push("Share… from the chat's menu left no read share with the person")
    const received = (await sharee.client.shares.received()).shares.find(
      (share) => share.resource.id === conversationId,
    )
    if (!received?.title)
      failures.push(
        `what is shared with the person names no title for the chat: ${JSON.stringify(received)}`,
      )
    other = await run.windowAs(sharee.secret)
    const reading = await openShared(run, other.page, conversationId, "read", failures)
    if (!reading) return
    if (
      !(await reading.locator("[data-shared-read-only]").isVisible()) ||
      (await reading.locator(css.field).count()) > 0
    )
      failures.push(
        "a chat shared to read offers more than Read only in the other window",
      )
    await offersNoOwnerSteps(other.page, reading, failures, "read")
    await expectShown(other.page, opening, failures)
    await shot(run, other.page, "read")
    const listing = await clickSharedWithYou(other.page)
    if (listing) {
      failures.push(listing)
      return
    }
    await shot(run, other.page, "list")

    const before = await held()
    await owner.client.shares.grant({
      requestId: id("comment"),
      resource,
      subject: person,
      access: "comment",
      expectedRevision: before?.revision,
    })
    const commenting = await openShared(
      run,
      other.page,
      conversationId,
      "comment",
      failures,
    )
    if (!commenting) return
    await offersNoOwnerSteps(other.page, commenting, failures, "comment")
    const remark = `a comment from the person it is shared with s${run.knobs.seed}`
    await sendFrom(commenting, remark)
    await expectShown(run.page, remark, failures)
    await expectShown(other.page, remark, failures)
    for (const [where, page, label] of [
      ["owner's", run.page, sharee.displayName],
      ["other", other.page, "You"],
    ]) {
      const line = page
        .locator("[data-note-comment]")
        .filter({ hasText: `${label} commented: ${remark}` })
      if (!(await line.first().isVisible()))
        failures.push(
          `the ${where} window does not show the comment as "${label} commented:"`,
        )
      const byId = page
        .locator("[data-note-comment]")
        .filter({ hasText: `${sharee.principalId} commented:` })
      if ((await byId.count()) > 0)
        failures.push(`the ${where} window labels the comment with a principal id`)
    }
    await shot(run, other.page, "comment")
    const note = await waitFor(async () => {
      const read = await owner.client.conversation.read(conversationId)
      return read.notes.find((each) => each.text === remark)
    }, 30_000)
    if (!note)
      failures.push("the comment from the other window was not kept beside the chat")
    else if (note.deliveryState !== "recorded")
      failures.push(
        `a comment through a comment share was ${note.deliveryState}, not recorded: it reaches the agent`,
      )
    const commented = await sends(
      prompt(run, STRESS.reply, step, " share-use comment send"),
    )
    if (commented === "allowed")
      failures.push("a person a chat was shared with to comment sent in it")
    await owner.client.shares.revoke({
      requestId: id("comment-stop"),
      resource,
      subject: person,
    })

    const used = await owner.client.shares.grant({
      requestId: id("use"),
      resource,
      subject: person,
      access: "use",
    })
    const driving = prompt(run, STRESS.reply, step, " share-use drive")
    if (run.stack.agent === "codex") {
      const drove = await sends(driving)
      if (drove !== "forbidden")
        failures.push(
          `driving a chat whose agent runs on a subscription: ${drove}, not forbidden`,
        )
    } else {
      const using = await openShared(run, other.page, conversationId, "use", failures)
      if (!using) return
      await offersNoOwnerSteps(other.page, using, failures, "use")
      await sendFrom(using, driving)
      await settled(as(run, sharee), conversationId, seen, driving, "completed", failures)
      await expectShown(run.page, driving, failures)
      await expectShown(other.page, driving, failures)
      await shot(run, other.page, "use")
    }

    await owner.client.shares.revoke({
      requestId: id("use-stop"),
      resource,
      subject: person,
      expectedRevision: used.revision,
    })
    if (run.stack.agent !== "codex") {
      const using = other.page.locator(`${css.focusedPane} .workspace-conversation`)
      await sendFrom(using, prompt(run, STRESS.reply, step, " share-use stopped window"))
      const ended = await other.page
        .locator("[data-shared-ended]")
        .waitFor({ timeout: 30_000 })
        .then(
          () => true,
          () => false,
        )
      if (!ended)
        failures.push(
          "the other window does not say their access ended once the share stopped",
        )
      else await shot(run, other.page, "ended")
    }
    const stopped = await sends(prompt(run, STRESS.reply, step, " share-use stopped"))
    if (stopped === "allowed") failures.push("a stopped use share still sent in the chat")

    const ends = Date.now() + 4_000
    await owner.client.shares.grant({
      requestId: id("use-ends"),
      resource,
      subject: person,
      access: "use",
      endsAtMs: ends,
    })
    const ended = await waitFor(async () => Date.now() > ends + 250, 15_000)
    if (!ended) failures.push("the use share's end time never passed")
    const late = await sends(prompt(run, STRESS.reply, step, " share-use ended"))
    if (late === "allowed")
      failures.push("a use share sent in the chat after its end time")
    const after = (await sharee.client.shares.received()).shares.find(
      (share) => share.resource.id === conversationId,
    )
    if (after?.title !== undefined || after?.owner !== undefined)
      failures.push(
        `an ended share still reads the chat's title or owner for the person: ${JSON.stringify(after)}`,
      )
    await owner.client.shares.revoke({
      requestId: id("use-ends-stop"),
      resource,
      subject: person,
    })

    await owner.client.shares.grant({
      requestId: id("deleted-read"),
      resource,
      subject: person,
      access: "read",
    })
    await sharedIssue(run, step, sharee, other, failures)

    run.deleted.add(conversationId)
    run.checked.splice(run.checked.indexOf(conversationId), 1)
    await owner.client.conversation.delete(conversationId)
    const deleted = (await sharee.client.shares.received()).shares.find(
      (share) => share.resource.id === conversationId,
    )
    if (deleted?.owner !== undefined || deleted?.title !== undefined)
      failures.push(
        `a deleted shared chat still reads an owner or title for the person: ${JSON.stringify(deleted)}`,
      )
  } finally {
    await other?.close().catch(() => {})
    await openStressConversation(run.page, run.main.id, run.main.title).catch(() => {})
    await group.close()
  }
}
