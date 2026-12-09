/**
 * What more than one conversation stress step shares: the run's constants
 * and the window and gateway helpers its steps call. Each step lives in its
 * own file under `../stress-steps/`.
 */
import {
  SAYS,
  STRESS,
  WATCH_CALLS,
} from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { CannotRun, log } from "./cli.mjs"
import { basename, join } from "node:path"
import { openStressConversation, selectStressModel } from "./stress-conversation.mjs"
import {
  composerControls,
  css,
  keys,
  names,
  offeredLabel,
  selectorFor,
} from "./selectors.mjs"
import { connectClient, waitFor } from "./gateway-stack.mjs"
import { existsSync, readFileSync, readdirSync } from "node:fs"

import { readWithReviews } from "../../../../scripts/conversation-smoke/reviews.mjs"
import { repoRoot } from "../../../../scripts/mcp-test-server/local-gateway.mjs"
import { reviewAnswerAcknowledged } from "./stress-review-answers.mjs"
import { setTimeout as sleep } from "node:timers/promises"
import { spawnSync } from "node:child_process"
import { messageEnded, turnEnded } from "../../../../scripts/mcp-test-server/evidence.mjs"
import { unlockVault } from "./vault.mjs"
import { writeView } from "./scripted-evidence.mjs"

export const INSTANCE = "conversation-stress"

/**
 * How long a conversation sits idle, unwatched, before the gateway parks its
 * agent in this run (`limits.agentIdleSeconds`). Short, so the run sees it;
 * the gateway looks four times within it.
 */
export const PARK_IDLE_SECONDS = 3

/**
 * How many chunks each answer of the `long` step streams, and how many bytes
 * each carries. One answer stays within the 16 KB of text the gateway's view
 * shows of a message, which clips a longer one; the saved history keeps all
 * of every answer.
 */
export const LONG_CHUNKS = 40

export const LONG_CHUNK_BYTES = 300

/** Chunks of an `oversized` answer: about 74 KB, past one view's 60 KB frame. */
export const OVERSIZED_CHUNKS = 240

export const fold = (text) =>
  String(text ?? "")
    .replace(/\s+/g, " ")
    .trim()

/** An error with its code and cause, which a client failure keeps apart from its message. */
export const explain = (error) =>
  [error?.message, error?.code, error?.cause?.message ?? error?.cause?.code]
    .filter(Boolean)
    .join(" · ")

export const dock = (page) => page.locator(css.conversationDock)

/**
 * The composer says nothing of its own: what a control has to say is its
 * tooltip (`ComposerNote`), so the docked composer holds no element but the
 * draft and its row, and no status line anywhere in it.
 */
export async function composerSaysNothing(page, when, failures) {
  const said = await dock(page)
    .locator(composerControls.said)
    .evaluateAll((nodes) => nodes.map((node) => node.outerHTML.slice(0, 160)))
    .catch(() => [])
  if (said.length)
    failures.push(
      `the composer said something of its own ${when}: ${JSON.stringify(said)}`,
    )
}

export async function pageText(page) {
  return fold(
    await page
      .locator(css.workspace)
      .innerText()
      .catch(() => ""),
  )
}

/** Waits up to `ms` for the window to show `text`. */
export const shows = (page, text, ms = 30_000) =>
  waitFor(async () => (await pageText(page)).includes(fold(text)), ms).then(Boolean)

/**
 * Reads until `ready` holds for the turn `at` names: a message index, or
 * `{ text }`, the turn the person sent as `text` (every text in a run is its
 * own). A read keeps only the latest turns and the agent's own turns can land
 * in between, so a sent turn is found by its text, never its position.
 */
export async function untilTurn(run, conversationId, at, ready, seconds = 60) {
  const end = Date.now() + seconds * 1000
  let view
  let turn
  do {
    try {
      view = await readWithReviews(run.client, conversationId)
      turn =
        typeof at === "number"
          ? view.messages[at]
          : view.messages.find((each) => each.userText === at.text)
      if (turn && ready(turn, view)) return { view, turn }
    } catch (error) {
      // A read across a restart fails; the next one is on the new client.
      log(`read ${conversationId}: ${error.message}`)
    }
    await sleep(200)
  } while (Date.now() < end)
  return { view, turn }
}

/**
 * Reads `conversationId` until `ready` holds for its whole view, which may
 * have no turns: a conversation whose first submit was refused has none.
 */
export async function untilView(run, conversationId, ready, seconds = 60) {
  const end = Date.now() + seconds * 1000
  let view
  do {
    try {
      view = await readWithReviews(run.client, conversationId)
      if (ready(view)) return { view }
    } catch (error) {
      log(`read ${conversationId}: ${error.message}`)
    }
    await sleep(200)
  } while (Date.now() < end)
  return { view }
}

export const ended = (turn) => turnEnded(turn.status)

/** The sidebar channel the main conversation is listed in. */
export const MAIN_CHANNEL = "Conversations"

export async function backToMain(run) {
  await run.page
    .locator(`${css.sidebar} nav`)
    .getByText(MAIN_CHANNEL, { exact: true })
    .first()
    .click({ timeout: 10_000 })
    .catch(() => {})
  await openStressConversation(run.page, run.main.id, run.main.title)
}

/** The row of the conversation `conversationId` in the window's list. */
export const sessionRow = (page, conversationId) =>
  page.locator(selectorFor.sessionListRowFor(conversationId))

/**
 * Chooses `label` in the More menu of `conversationId`'s row: the pointer
 * over the row shows its buttons, as a person sees them. The list re-sorts
 * as other conversations change, which can move the row out from under the
 * pointer and hide the button again; a person points at the row again, and
 * so does this, until the button takes the click.
 */
export async function choose(page, conversationId, label) {
  const row = sessionRow(page, conversationId)
  const more = row.locator('[data-session-action="more"]')
  const end = Date.now() + 20_000
  for (;;) {
    await row.hover({ timeout: 15_000 })
    try {
      await more.click({ timeout: 2_000 })
      break
    } catch (error) {
      if (Date.now() > end) throw error
    }
  }
  await page
    .getByRole("menuitem", { name: label, exact: true })
    .click({ timeout: 10_000 })
}

/**
 * Types `text` into the open conversation's composer and presses Send.
 * Resolves with the turns the conversation already had, so a turn after it
 * is one not among them. A read keeps only the latest turns, so a turn is
 * never found by its position. A send the window refuses or keeps is a
 * failure, not a retry. `known`, the turns the caller already read, skips
 * that read, which opens the conversation's agent. `where` is the composer,
 * when more than one pane shows one.
 */
export async function send(
  run,
  conversationId,
  text,
  failures,
  known,
  where = dock(run.page),
) {
  const before = known ?? (await seenTurns(run, conversationId))
  const box = where.locator("textarea")
  await box.fill(text)
  const button = where.getByRole(...composerControls.send)
  await button.click({ timeout: 10_000 })
  const taken = await waitFor(async () => (await box.inputValue()) === "", 10_000)
  if (!taken) failures.push(`the composer kept ${JSON.stringify(text)} after Send`)
  run.sent.set(conversationId, (run.sent.get(conversationId) ?? 0) + 1)
  return before
}

/** The execution ids of the turns `conversationId` has now. */
export async function seenTurns(run, conversationId) {
  const view = await run.client.conversation.read(conversationId)
  return new Set(view.messages.map((each) => each.executionId))
}

/**
 * The newest turn the gateway sent again on behalf of the one sent as `text`:
 * a message held behind a failure is stopped with it and sent again. The
 * agent is given a notice before the text; the view keeps the person's own
 * words and marks the turn `retried`.
 */
export function carried(view, seen, text) {
  return view.messages.findLast(
    (each) =>
      !seen.has(each.executionId) && each.retried === true && each.userText === text,
  )
}

/** Back to the workspace from Settings. */
export async function leaveTerminalSettings(page) {
  if (!(await page.$(css.settings))) return
  await page.getByRole("button", { name: names.leaveSettings }).first().click()
  await page.waitForSelector(css.settings, { state: "detached", timeout: 10_000 })
}

export async function settled(
  run,
  conversationId,
  seen,
  text,
  status,
  failures,
  seconds = 60,
) {
  const end = Date.now() + seconds * 1000
  let view
  let turn
  do {
    try {
      view = await readWithReviews(run.client, conversationId)
      turn = view.messages.find((each) => each.userText === text)
      if (turn?.status === "cancelled" && status !== "cancelled")
        turn = carried(view, seen, text) ?? turn
      if (turn && ended(turn) && !(turn.status === "cancelled" && status !== "cancelled"))
        break
    } catch (error) {
      log(`read ${conversationId}: ${error.message}`)
    }
    await sleep(200)
  } while (Date.now() < end)
  if (!turn) {
    failures.push(
      `${JSON.stringify(text)} is not in the conversation after ${seconds} s: ${JSON.stringify(
        view?.messages
          .filter((each) => !seen.has(each.executionId))
          .map((each) => [each.status, each.userText.slice(0, 60)]),
      )}`,
    )
    return { view }
  }
  const copies = view.messages.filter((each) => each.userText === text).length
  if (copies !== 1) failures.push(`${JSON.stringify(text)} was sent ${copies} times`)
  if (!ended(turn)) failures.push(`${JSON.stringify(text)} is still ${turn.status}`)
  else if (turn.status !== status)
    failures.push(
      `${JSON.stringify(text)} ended ${turn.status}${turn.error ? ` (${turn.error})` : ""}, not ${status}`,
    )
  return { view, turn }
}

export async function expectShown(page, text, failures, ms) {
  if (!(await shows(page, text, ms)))
    failures.push(`the window does not show ${JSON.stringify(text)}`)
}

/**
 * How long a review the deadline would deny waits, as the gateway arms it
 * when `agents.reviewWaitSeconds` is left out (`REVIEW_WAIT` in
 * crates/nessa-server/src/composition/agent.rs). The stress gateway leaves it
 * out, so this is the default a person gets.
 */
export const REVIEW_WAIT_MS = 300_000

/** The visible agent card, once there is one; `null` after `ms`. */
export async function card(page, ms = 30_000) {
  const cards = page.locator(css.agentApproval)
  const seen = await cards
    .first()
    .waitFor({ timeout: ms })
    .then(() => true)
    .catch(() => false)
  return seen ? cards : null
}

/** Answers the one card shown, by the effect `answer` names, from the review's own options. */
export async function answerCard(
  run,
  conversationId,
  answer,
  failures,
  reason,
  { click, review } = {},
) {
  const cards = await card(run.page)
  if (!cards) {
    failures.push(
      `no approval card${reason ? ` for ${JSON.stringify(reason)}` : ""} within 30 s`,
    )
    return false
  }
  // The card just answered can still be leaving: the one to answer is the
  // card of the review with that title. A card names its review by key
  // (`data-review`), since an agent's card does not repeat its title.
  const { view } = await untilTurn(
    run,
    conversationId,
    0,
    (_turn, current) =>
      current.permissions.some(
        (each) =>
          (!reason || each.title === reason) && (!review || each.review === review),
      ),
    10,
  )
  const permission = view?.permissions?.find(
    (each) => (!reason || each.title === reason) && (!review || each.review === review),
  )
  const asking = permission
    ? cards.and(run.page.locator(`[data-review="${permission.review}"]`))
    : cards
  const showsIt = await asking
    .first()
    .waitFor({ timeout: 30_000 })
    .then(() => true)
    .catch(() => false)
  if (!showsIt) {
    failures.push(`no card for the review ${JSON.stringify(reason ?? review)}`)
    return false
  }
  if (!(await waitFor(async () => (await cards.count()) === 1, 5_000)))
    failures.push(`${await cards.count()} approval cards shown, not 1`)
  // A review the deadline would deny waits long enough to answer from the
  // phone, and the card counts it down in minutes.
  const deadline = permission?.deadline
  if (deadline?.effect === "deny") {
    if (deadline.waitMs !== REVIEW_WAIT_MS)
      failures.push(
        `a review waits ${deadline.waitMs} ms before it is denied, not ${REVIEW_WAIT_MS}`,
      )
    const said = await asking
      .first()
      .locator('[role="timer"]')
      .getAttribute("aria-label", { timeout: 5_000 })
      .catch(() => null)
    if (!said || !/within \d+ minutes?,/.test(said))
      failures.push(`the card's countdown says ${JSON.stringify(said)}, not minutes`)
  }
  const label = offeredLabel(permission?.options, answer === "allow" ? "allow" : "deny")
  if (!label) {
    failures.push(`the review offers no ${answer}`)
    return false
  }
  const option = permission.options.find((each) => each.effect === answer)
  const observation = run.reviewAnswers.begin({
    conversationId,
    executionId: permission.executionId,
    review: permission.review,
    permissionId: permission.permissionId,
    optionId: option.id,
  })
  let acknowledged = false
  let gone
  try {
    if (click) await click(label)
    else
      await asking
        .first()
        .getByRole("button", { name: label, exact: true })
        .click({ timeout: 10_000 })
    ;[acknowledged, gone] = await Promise.all([
      waitFor(() => observation.acknowledged(), 30_000),
      waitFor(async () => {
        const current = await readWithReviews(run.client, conversationId)
        return !current.permissions.some((each) => each.review === permission.review)
      }, 30_000),
    ])
  } finally {
    const evidence = observation.finish()
    acknowledged = reviewAnswerAcknowledged(evidence, acknowledged)
    run.reviewAnswerEvidence.push(evidence)
    if (run.evidence)
      writeView(
        run.evidence,
        `views/${run.engine}-review-answers.json`,
        run.reviewAnswerEvidence,
      )
    if (!acknowledged)
      failures.push(
        `the answer to ${JSON.stringify(reason ?? permission.title)} was ${evidence.outcome}`,
      )
  }
  if (!gone)
    failures.push(
      `the answered review ${JSON.stringify(reason ?? permission.title)} is still listed`,
    )
  return acknowledged && gone
}

/** Picks `mode` in the open conversation's access shield. */
export async function pickAccess(page, mode) {
  await dock(page).locator(composerControls.access).click({ timeout: 10_000 })
  await page.locator(composerControls.accessMenu).waitFor({ timeout: 10_000 })
  await page
    .locator(composerControls.accessMenu)
    .getByRole(...composerControls.accessItem[mode])
    .click({ timeout: 10_000 })
  // Menu teardown restores focus asynchronously. Finish that interaction
  // before the next fill focuses a field and inserts its text separately.
  const restored = await waitFor(
    () =>
      dock(page)
        .locator(composerControls.access)
        .evaluate((node) => node === document.activeElement),
    10_000,
  )
  if (!restored) throw new Error("the access menu did not restore focus to its control")
}

/** Waits for the gateway to say the conversation runs at `mode`. */
export const accessIs = (run, conversationId, mode, ms = 20_000) =>
  waitFor(async () => {
    try {
      return (await run.client.conversation.read(conversationId)).approvalMode === mode
    } catch {
      return false
    }
  }, ms)

export const prompt = (run, phrase, step, extra = "") =>
  `${phrase} r${step.index}${extra} s${run.knobs.seed}`

/**
 * One `issue.*` call on the check's connection. `@nessa/client` has no issue
 * API yet, so it goes on the connection's own requester: the person's side of
 * an `issue` step, which no window surface calls yet.
 */
export const issueCall = (run, method, params) => run.client.wire.request(method, params)

/**
 * Follow one project's issues (`issue.subscribe`): every `issue.changed`
 * frame of the subscription, in order, from the moment it replies.
 */
export async function followIssues(run, projectId) {
  const frames = []
  let subscriptionId
  const early = []
  const off = run.client.wire.onEvent("issue.changed", (payload) => {
    if (subscriptionId === undefined) early.push(payload)
    else if (payload?.subscriptionId === subscriptionId) frames.push(payload)
  })
  const reply = await issueCall(run, "issue.subscribe", { projectId })
  subscriptionId = reply.subscriptionId
  frames.push(...early.filter((each) => each?.subscriptionId === subscriptionId))
  return {
    reply,
    frames,
    async until(ready, seconds = 30) {
      const end = Date.now() + seconds * 1000
      while (Date.now() < end) {
        const found = frames.find(ready)
        if (found) return found
        await new Promise((resolve) => setTimeout(resolve, 100))
      }
      return undefined
    },
    async stop() {
      off()
      await issueCall(run, "issue.unsubscribe", { subscriptionId }).catch(() => {})
    },
  }
}

/** A turn's text parts, joined. */
export const turnText = (turn) =>
  (turn?.parts ?? [])
    .filter((part) => part.kind === "text")
    .map((part) => part.text)
    .join("")

/**
 * Every turn-origin audit record the gateway has written
 * (`turn_origin_audit.rs`): one per attempt at a send.
 */
export function turnOrigins(run) {
  const audit = join(
    run.stack.gateway.directory,
    "ci",
    "instances",
    INSTANCE,
    "conversations",
    "audit",
    "turn-origins",
  )
  if (!existsSync(audit)) return []
  return readdirSync(audit)
    .filter((name) => name.endsWith(".json"))
    .map((name) => JSON.parse(readFileSync(join(audit, name), "utf8")))
}

/** The scripted agent a `handoff` step switches to: the one the run does not start on. */
export function otherAgent(agent) {
  return agent === "claude" ? "codex" : "claude"
}

/** Picks `model` in a composer's or a new channel's picker, by its exact name. */
export async function pickModel(page, picker, model) {
  await selectStressModel(page, picker, model.displayName)
}

/**
 * Makes a channel with the sidebar's + as a person does, answering each
 * question as it is asked, and answers the gateway's listing of it; `null`
 * when it was not made. With `refusedFolder`, that folder is chosen first and
 * Create must be refused at the folder question, before a folder made for it
 * is taken instead. With `dropped`, those files and folders are dragged onto
 * the window as the host tells it (`dropOnChannel`).
 */
export async function makeChannel(
  run,
  failures,
  {
    name,
    folder,
    refusedFolder,
    notes,
    resource,
    dropped,
    model,
    coordinator = true,
    owner,
    ownerShot,
  },
) {
  const { page } = run
  const pick = (kind, value) =>
    page.evaluate(
      ([kind, value]) => window.__fakeHostPicks[kind].push(value),
      [kind, value],
    )
  const asking = (stepName) =>
    page
      .locator(`${css.newChannelAsked}[data-step="${stepName}"]`)
      .waitFor({ timeout: 10_000 })
      .then(() => true)
      .catch(() => {
        failures.push(`the new channel flow never asked its ${stepName}`)
        return false
      })
  // With evidence asked for, each question is photographed as it is asked.
  const photograph = (label) =>
    run.evidence
      ? page
          .screenshot({ path: join(run.evidence, `channel-${run.engine}-${label}.png`) })
          .catch(() => {})
      : Promise.resolve()
  const head = page.locator(`${css.sidebar} .workspace-section-head`).first()
  await head.hover()
  await head.locator(css.channelAdd).click({ timeout: 10_000 })
  const flow = page.locator(css.newChannel)
  if (!(await asking("name"))) return null
  // One title and no instructions under it; the field sits right under the
  // question it answers, not at the foot of an empty page.
  if ((await flow.locator(".new-channel-head p").count()) !== 0)
    failures.push("the New channel title still has a line of instructions under it")
  const gap = await page.evaluate((flow) => {
    const asked = document.querySelector(`${flow} .new-channel-asked`)
    const composer = document.querySelector(`${flow} .new-channel-composer-row`)
    return asked && composer
      ? composer.getBoundingClientRect().top - asked.getBoundingClientRect().bottom
      : null
  }, css.newChannel)
  if (gap === null || gap > 64)
    failures.push(
      `the New channel field is ${gap}px below its question, not right under it`,
    )
  await page.locator(`${css.newChannelField}[data-step="name"]`).fill(name)
  await photograph(`${name}-1-name`)
  await page.keyboard.press(keys.enter)
  // Advanced asks who owns it whenever the gateway lists a team the person
  // reaches (the organization itself counts): `owner` names the team, and
  // without one it stays the person's own.
  const ownerAsked = page.locator(`${css.newChannelAsked}[data-step="owner"]`)
  const folderAsked = page.locator(`${css.newChannelAsked}[data-step="folder"]`)
  await waitFor(
    async () => (await ownerAsked.count()) + (await folderAsked.count()) > 0,
    10_000,
  )
  if (await ownerAsked.count()) {
    const choice = flow.getByRole("radio", {
      name: new RegExp(
        `^${(owner ?? "Just you").replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}`,
      ),
    })
    await photograph(`${name}-1b-owner`)
    await ownerShot?.()
    await choice.click({ timeout: 5_000 })
  } else if (owner) {
    failures.push(`the new channel flow never asked who owns it, to give it to ${owner}`)
    return null
  }
  if (!(await asking("folder"))) return null
  const folderChoice = refusedFolder ?? folder
  if (folderChoice) {
    await pick("folders", folderChoice)
    await flow.getByRole("button", { name: "Choose a folder…" }).click()
    await flow
      .getByRole("button", { name: "Use this folder" })
      .waitFor({ timeout: 5_000 })
    await photograph(`${name}-2-folder`)
    await flow.getByRole("button", { name: "Use this folder" }).click()
  } else {
    await flow.getByRole("button", { name: "Make one for me" }).click()
  }
  if (!(await asking("coordinator"))) return null
  // Every agent runs on this machine (ADR 1417): the flow asks no location,
  // and says nothing about clouds.
  if (
    (await flow.getByLabel("Main agent location").count()) ||
    (await flow.getByLabel("New threads location").count()) ||
    (await flow.locator("[data-cloud-connect]").count())
  )
    failures.push("the new channel flow still asks where its agents run")
  // On unless asked off; either way it can be switched later in settings.
  const coordinatorChoice = flow.locator("[data-new-channel-coordinator]")
  if ((await coordinatorChoice.inputValue()) !== "on")
    failures.push("a new channel's coordinator is not on until it is turned off")
  if (!coordinator) await coordinatorChoice.selectOption("off")
  await photograph(`${name}-3-coordinator`)
  await flow.locator(".new-channel-placement").focus()
  await page.keyboard.press(keys.enter)
  if (!(await asking("issues"))) return null
  const issuesChoice = flow.locator("[data-new-channel-issues]")
  if ((await issuesChoice.inputValue()) !== "nessa")
    failures.push("a new channel's issues do not start in Nessa")
  await flow.locator(".new-channel-placement:has([data-new-channel-issues])").focus()
  await page.keyboard.press(keys.enter)
  if (!(await asking("model"))) return null
  await photograph(`${name}-3-model`)
  if (model) {
    await pickModel(page, flow.locator(css.modelChip), model)
    await flow.getByRole("button", { name: "Use this model", exact: true }).click()
  } else await page.keyboard.press(keys.enter)
  if (!(await asking("notes"))) return null
  await saidWhole(page, `${css.newChannelField}[data-step="notes"]`, "notes", failures)
  if (notes) await page.locator(`${css.newChannelField}[data-step="notes"]`).fill(notes)
  await photograph(`${name}-4-notes`)
  await page.keyboard.press(keys.enter)
  if (!(await asking("resources"))) return null
  if (resource) {
    await pick("resources", [resource])
    await flow.getByRole("button", { name: "Add files…" }).click()
    const row = flow.locator(css.newChannelResource, { hasText: basename(resource) })
    if (
      !(await row.waitFor({ timeout: 5_000 }).then(
        () => true,
        () => false,
      ))
    )
      failures.push(`the attached ${basename(resource)} is not listed in the flow`)
  }
  if (dropped) await dropOnChannel(run, failures, dropped, photograph, name)
  await photograph(`${name}-5-resources`)
  const create = flow.getByRole("button", { name: /^Create channel/ })
  await create.click()
  if (refusedFolder) {
    if (!(await asking("folder"))) return null
    const said = await flow
      .locator(`${css.newChannelAsked}[data-step="folder"]`)
      .getByText("Agents can’t work there", { exact: false })
      .waitFor({ timeout: 10_000 })
      .then(
        () => true,
        () => false,
      )
    if (!said)
      failures.push(`choosing ${refusedFolder} was not refused at the folder question`)
    await photograph(`${name}-6-refused`)
    await flow.getByRole("button", { name: "Make one for me" }).click()
    await create.click()
  }
  const gone = await flow.waitFor({ state: "detached", timeout: 15_000 }).then(
    () => true,
    () => false,
  )
  if (!gone) {
    failures.push(
      `the channel ${name} was not made: ${fold(await flow.innerText().catch(() => ""))}`,
    )
    await page.keyboard.press(keys.escape)
    return null
  }
  const { channels } = await run.client.channels.list()
  const listed = channels.find((channel) => channel.name === name)
  if (!listed) failures.push(`the gateway does not list the channel ${name}`)
  if (listed && listed.coordinatorOn !== coordinator)
    failures.push(
      `the channel ${name} was made with its coordinator ${listed.coordinatorOn ? "on" : "off"}`,
    )
  if (listed && !listed.coordinatorConversationId)
    failures.push(`the channel ${name} did not retain its main identity`)
  // Every channel runs here (ADR 1417): the listing names no place at all.
  if (listed && ("coordinatorPlacement" in listed || "threadPlacement" in listed))
    failures.push(`the channel ${name} is still listed with a placement`)
  return listed ?? null
}

/** The desktop window's least width, as `tauri.conf.json` sets it. */
export const NARROWEST_WINDOW = 800

/**
 * The composer's hint for a question (a span's text, or an empty field's
 * placeholder) fits its box on one line, whole: it is neither wrapped nor
 * cut short. Measured as the text itself, in the box's own font, so a hint
 * that is clipped to one line still fails.
 */
export async function saidWhole(page, selector, question, failures) {
  // At the narrowest the desktop window goes (`minWidth` in tauri.conf.json),
  // where the composer has the least room.
  const size = page.viewportSize()
  if (size) await page.setViewportSize({ width: NARROWEST_WINDOW, height: size.height })
  const said = await page.locator(selector).evaluate((node) => {
    const text =
      "placeholder" in node && node.value === "" ? node.placeholder : node.textContent
    const style = getComputedStyle(node)
    const context = document.createElement("canvas").getContext("2d")
    context.font = `${style.fontWeight} ${style.fontSize} ${style.fontFamily}`
    const room =
      node.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight)
    return { text, wide: context.measureText(text).width, room }
  })
  if (size) await page.setViewportSize(size)
  if (said.wide > said.room + 1)
    failures.push(
      `the ${question} question's hint "${said.text}" needs ${Math.ceil(said.wide)}px on one line; it has ${Math.floor(said.room)}px`,
    )
}

/**
 * Drags `dropped` (each `{ path, kind }`) onto the window while the flow asks
 * for files, as the host tells the page: a drag over it lights the whole flow
 * as the drop target, and the drop lists each path with its kind's icon, once,
 * after anything already attached, and puts the target out.
 */
export async function dropOnChannel(run, failures, dropped, photograph, name) {
  const { page } = run
  const flow = page.locator(css.newChannel)
  const heard = await waitFor(
    () => page.evaluate(() => window.__fakeHostListening("nessa://paths-dropped") > 0),
    5_000,
  )
  if (!heard) {
    failures.push("the new channel flow does not listen for dropped files")
    return
  }
  // The hint says it whole, on one line, and the count is short.
  await saidWhole(page, `${css.newChannel} .new-channel-hint`, "files", failures)
  const count = (await flow.locator(".new-channel-count").innerText()).trim()
  if (!/^\d\/\d$/.test(count))
    failures.push(`the flow counts its questions as "${count}"`)
  const emit = (event, payload) =>
    page.evaluate(
      ([event, payload]) => window.__fakeHostEmit(event, payload),
      [event, payload],
    )
  await emit("nessa://paths-dragging", { dragging: true })
  const target = page.locator(`${css.newChannel}[data-dropping] ${css.newChannelDrop}`)
  if (
    !(await target.waitFor({ timeout: 5_000 }).then(
      () => true,
      () => false,
    ))
  ) {
    failures.push("a drag over the new channel flow shows no drop target")
  } else {
    await photograph(`${name}-5-drop-target`)
  }
  const before = await flow.locator(css.newChannelResource).count()
  // The host says the drag is gone as it lets go and names the drop, then,
  // once it has looked at them, which paths that drop held.
  await emit("nessa://paths-dragging", { dragging: false })
  await emit("nessa://paths-drop-began", { drop: `stress-${name}` })
  // Until the paths come, Create waits: the draft is not yet what was dropped.
  const create = flow.getByRole("button", { name: /^Create channel/ })
  const held = await waitFor(() => create.isDisabled(), 2_000)
  if (!held) failures.push("Create can be pressed while dropped files are still coming")
  await emit("nessa://paths-dropped", {
    drop: `stress-${name}`,
    paths: [...dropped, dropped[0]],
    unread: 0,
  })
  const listed = await waitFor(
    async () =>
      (await flow.locator(css.newChannelResource).count()) === before + dropped.length,
    5_000,
  )
  if (!listed)
    failures.push(
      `dropping ${dropped.length} paths listed ${(await flow.locator(css.newChannelResource).count()) - before}`,
    )
  for (const { path, kind } of dropped) {
    const row = flow.locator(css.newChannelResource, { hasText: basename(path) })
    const listedAs = await row
      .getAttribute("data-kind", { timeout: 2_000 })
      .catch(() => null)
    if (listedAs !== kind)
      failures.push(
        `the dropped ${basename(path)} is listed as ${listedAs ?? "nothing"}, not ${kind}`,
      )
  }
  // Out, and the questions back at full ink once their fade settles.
  const out = await waitFor(
    () =>
      page.evaluate(
        ([flow, drop]) =>
          document.querySelector(drop) === null &&
          getComputedStyle(document.querySelector(`${flow} .new-channel-scroll`))
            .opacity === "1",
        [css.newChannel, css.newChannelDrop],
      ),
    2_000,
  )
  if (!out) failures.push("the drop target stays lit after the drop")
}

/** The enrolled-peer example (`read_only_sync`), built beside the gateway. */
export function peerExampleBin() {
  const bin = join(repoRoot, "target/debug/examples/read_only_sync")
  if (!existsSync(bin))
    throw new Error(
      "the peer example is not built (cargo build -p nessa-client-core --example read_only_sync)",
    )
  return bin
}

/** The last JSON object `read_only_sync` wrote. Diagnostics stay on stderr. */
export function peerOutcome(text) {
  const lines = text.trim().split("\n")
  for (let index = lines.length - 1; index >= 0; index -= 1) {
    if (!lines[index].startsWith("{")) continue
    try {
      return JSON.parse(lines[index])
    } catch {
      return null
    }
  }
  return null
}

/** Run one peer-example command. `input` is the enrollment code for `pair`. */
export function peerExample(args, input) {
  const result = spawnSync(peerExampleBin(), args, {
    input,
    encoding: "utf8",
    timeout: 60_000,
  })
  return {
    status: result.status,
    outcome: peerOutcome(result.stdout ?? ""),
    stderr: (result.stderr ?? "").trim(),
    error: result.error,
  }
}

export async function windowRead(run, conversationId, step, extra, failures, holds) {
  let said
  for (let attempt = 1; attempt <= 3; attempt += 1) {
    const phrase = step.kind === "browserTab" ? STRESS.browserWindow : STRESS.window
    const text = prompt(run, phrase, step, `${extra} a${attempt}`)
    // The pane asking is the focused one: its composer is the one typed in.
    const seen = await send(
      run,
      conversationId,
      text,
      failures,
      undefined,
      run.page.locator(css.focusedPane).locator(css.conversationDock),
    )
    const { turn } = await settled(run, conversationId, seen, text, "completed", failures)
    if (!turn) return null
    const reply = (turn.parts ?? []).map((part) => part.text ?? "").join("")
    const at = reply.indexOf(SAYS.window)
    try {
      said = JSON.parse(reply.slice(at + SAYS.window.length))
    } catch {
      failures.push(`the window turn did not say what it read: ${reply.slice(0, 120)}`)
      return null
    }
    await expectShown(run.page, `${SAYS.window}{`, failures)
    if (holds(said)) return said
    await sleep(500)
  }
  failures.push(`${extra.trim()}, the agent read the window as ${JSON.stringify(said)}`)
  return null
}

export async function openLinkedDevices(page) {
  if (!(await page.$(css.settings))) await page.keyboard.press(keys.settings)
  await page.locator(css.settingsCategory, { hasText: names.connections }).click()
  // Connections opens on Accounts, whose rows read the vault: a locked Nessa
  // asks to be unlocked before the tabs take a click.
  await page
    .locator('[data-vault-dialog="unlock"]')
    .waitFor({ timeout: 2_000 })
    .then(() => unlockVault(page))
    .catch(() => {})
  await page.locator(css.settingsTab, { hasText: names.linkedDevices }).click()
}

/** What the gateway's own setup route says about the stack's agent now. */
export async function readiness(run) {
  const response = await fetch(`${run.stack.gateway.url}/onboarding/agents`).catch(
    (error) => ({ ok: false, status: error.message }),
  )
  return response.ok
    ? (await response.json()).agents.find((each) => each.id === run.stack.agent)
        ?.readiness
    : `no answer (${response.status})`
}

/**
 * The setup route's answer for the stack's agent, waited on until it says
 * `wanted` or ten seconds pass. Returns the last answer.
 */
export async function waitForReadiness(run, wanted) {
  let said
  await waitFor(async () => (said = await readiness(run)) === wanted, 10_000)
  return said
}

/** Leaves Settings: Esc does not close it; its back control returns to the app. */
/** Settings › Connections › Gateways. */
export async function openGateways(page) {
  if (!(await page.$(css.settings))) await page.keyboard.press(keys.settings)
  await page.locator(css.settingsCategory, { hasText: names.connections }).click()
  const tab = page.locator(css.settingsTab, { hasText: "Gateways" })
  await tab.waitFor()
  if ((await tab.getAttribute("aria-selected")) !== "true") await tab.click()
}

export async function closeSettings(page) {
  await page.getByRole("button", { name: "Back to nessa Studio" }).first().click()
  await page.waitForSelector(css.settings, { state: "detached", timeout: 10_000 })
}

/**
 * Turns native linking `enabled` with the switch on the Linked devices tab,
 * already open. The gateway saves config.json and starts itself again in
 * the same process; the window comes back to the new state, and the run's
 * client is connected again. Resolves whether all of that held. Called with
 * nothing else in flight (`run.exclusive`).
 */
export async function switchLinking(run, enabled, failures) {
  const gateway = run.stack.gateway
  const config = join(gateway.directory, "ci", "instances", INSTANCE, "config.json")
  const pid = gateway.server.pid
  const want = enabled ? "on" : "off"
  const before = await waitFor(
    async () =>
      (await run.page.locator(css.linked).getAttribute("data-linked")) ===
      (enabled ? "off" : "on"),
    30_000,
  )
  if (!before) {
    failures.push(`linking was not ${enabled ? "off" : "on"} before the switch`)
    return false
  }
  let held = false
  await run.restartConsole.during(run.opened, async () => {
    const before = failures.length
    const old = run.client
    run.restarts += 1
    await run.page.locator(css.linkingSwitch).click()
    const shown = await waitFor(
      async () =>
        (await run.page.locator(css.linked).getAttribute("data-linked")) === want,
      60_000,
    )
    if (!shown) failures.push(`the window did not come back with linking ${want}`)
    old.close()
    run.client = await connectClient(gateway, INSTANCE, "panel")
    const answered = await run.client.pairing.pending().then(
      () => "on",
      (error) => (error?.refusal === "pairing_not_configured" ? "off" : String(error)),
    )
    if (answered !== want)
      failures.push(`the gateway answers linking ${answered}, not ${want}`)
    const saved = JSON.parse(readFileSync(config, "utf8")).native
    if (
      (saved?.enabled !== false) !== enabled ||
      saved?.listenAddress !== run.nativeListen
    )
      failures.push(`config.json holds native ${JSON.stringify(saved)}`)
    if (gateway.server.pid !== pid || gateway.server.exitCode !== null)
      failures.push("the gateway did not start again in the same process")
    held = failures.length === before
    return held
  })
  return held
}

/**
 * What a watch turn's reads came to, as the agent said it: of `WATCH_CALLS`
 * at once, some were refused for want of room and the rest waited, and
 * nothing else happened to any of them.
 */
export function watched(turn, failures) {
  const said = (turn.parts ?? []).map((part) => part.text ?? "").join("")
  const at = said.indexOf(SAYS.watched)
  let results
  try {
    results = JSON.parse(said.slice(at + SAYS.watched.length))
  } catch {
    failures.push(
      `the watch turn did not say what its reads came to: ${said.slice(0, 120)}`,
    )
    return
  }
  if (!Array.isArray(results) || results.length !== WATCH_CALLS) {
    failures.push(`the watch turn made ${results?.length} reads, not ${WATCH_CALLS}`)
    return
  }
  const refused = results.filter((each) => each?.error)
  const waited = results.filter((each) => !each?.error)
  // The agent's own server takes only so many calls at once, and of those
  // the conversation only so many waiting reads: both refusals are expected.
  const other = refused.filter(
    (each) => !["subscription_capacity", "call_refused"].includes(each.error),
  )
  if (other.length)
    failures.push(`reads were refused ${[...new Set(other.map((each) => each.error))]}`)
  if (!refused.some((each) => each.error === "subscription_capacity"))
    failures.push(`no read of ${WATCH_CALLS} at once was refused for want of room`)
  if (!waited.length) failures.push("no read at all was taken")
  if (waited.some((each) => each.timedOut !== true && !each.events?.length))
    failures.push("a read that was taken neither waited nor returned events")
}

export async function titleOf(run, conversationId) {
  const title = await waitFor(async () => {
    const { conversations } = await run.client.conversation.list({})
    return conversations.find((each) => each.conversationId === conversationId)?.title
  }, 15_000)
  if (!title)
    throw new CannotRun(`conversation ${conversationId} has no title to find it by`)
  return title
}

/** What the window has told the host about waiting reviews (`fake-host.mjs`). */
export const hostNotices = (page) => page.evaluate(() => window.__fakeHostNotices ?? null)

export const sameNotice = (a, b) =>
  a.conversationId === b.conversationId &&
  a.executionId === b.executionId &&
  a.permissionId === b.permissionId

/** Waits for the host to take `notice` back once its review was `how`. */
/**
 * The Needs you page's layout contract, by its rects: the question, the
 * answer label and the first choice's radio start at one left edge (within a
 * pixel), the page never scrolls sideways, and Decide is inside the view and
 * the window.
 */
export async function measureDecisions(page, askId, when, failures) {
  const read = await page.evaluate((id) => {
    const frame = document.querySelector(`[data-decisions-decide="${CSS.escape(id)}"]`)
    const panel = frame?.closest("[data-decisions-view]")
    const question = frame?.querySelector("[data-decisions-question]")
    const label = frame?.querySelector(".decisions-view-label")
    const radio = frame?.querySelector('.decisions-view-choice input[type="radio"]')
    const send = frame?.querySelector("[data-decisions-send]")
    const scroll = frame?.closest(".decisions-view-scroll")
    if (!frame || !panel || !question || !send) return null
    const textLeft = (element) => {
      const range = document.createRange()
      range.selectNodeContents(element)
      return range.getBoundingClientRect().left
    }
    const box = (element) => element.getBoundingClientRect().toJSON()
    return {
      edges: [
        textLeft(question),
        ...(label ? [textLeft(label)] : []),
        ...(radio
          ? [radio.closest(".decisions-view-card").getBoundingClientRect().left]
          : []),
      ],
      sideways: scroll ? scroll.scrollWidth - scroll.clientWidth : 0,
      panel: box(panel),
      send: box(send),
      viewport: { width: innerWidth, height: innerHeight },
    }
  }, askId)
  if (!read) {
    failures.push(`Needs you ${when}: its decision could not be measured`)
    return
  }
  if (Math.max(...read.edges) - Math.min(...read.edges) > 1)
    failures.push(
      `Needs you ${when}: the question, Your answer and its card start at ${read.edges.map((each) => each.toFixed(1)).join(", ")}, not one edge`,
    )
  if (read.sideways > 1)
    failures.push(`Needs you ${when}: the page scrolls ${read.sideways}px sideways`)
  const { send, panel, viewport } = read
  if (
    send.left < panel.left ||
    send.right > panel.right ||
    send.top < 0 ||
    send.bottom > viewport.height ||
    send.right > viewport.width
  )
    failures.push(
      `Needs you ${when}: Decide is at ${JSON.stringify(send)}, outside the view or window (${viewport.width}×${viewport.height})`,
    )
}

export async function noticeTakenBack(run, notice, how, failures) {
  const gone = await waitFor(async () => {
    const notices = await hostNotices(run.page)
    return (
      notices !== null &&
      !notices.up.some((each) => sameNotice(each, notice)) &&
      notices.withdrawn.some((each) => sameNotice(each, notice))
    )
  }, 15_000)
  if (!gone) failures.push(`the notice of a review ${how} was not taken back`)
}

export async function atRest(run, ids) {
  const failures = []
  for (const conversationId of ids) {
    const { view } = await untilView(
      run,
      conversationId,
      (current) =>
        current.messages.every((each) => messageEnded(current, each)) &&
        current.pending.length === 0,
      60,
    )
    if (!view) {
      failures.push(`${conversationId} could not be read`)
      continue
    }
    const running = view.messages.filter((each) => !messageEnded(view, each))
    if (running.length)
      failures.push(`${conversationId} still has ${running.length} turns at work`)
    for (const turn of view.messages) {
      const said = `${turn.error ?? ""} ${(turn.parts ?? []).map((part) => part.text ?? "").join(" ")}`
      if (/Denied automatically|No human answered/i.test(said))
        failures.push(`${conversationId}: a review was denied automatically`)
      if (/display limit/i.test(said))
        failures.push(`${conversationId}: a review was hidden`)
    }
    if (view.permissions.length) failures.push(`${conversationId} still has open reviews`)
  }
  // Every review settled, so the host shows none of their notices.
  const cleared = await waitFor(async () => {
    const notices = await hostNotices(run.page)
    return notices !== null && notices.syncs > 0 && notices.up.length === 0
  }, 15_000)
  if (!cleared) {
    const notices = await hostNotices(run.page)
    failures.push(
      !notices?.syncs
        ? "the window never told the host which reviews wait"
        : `${notices.up.length} review notices are still up`,
    )
  }
  const text = await pageText(run.page)
  if (/display limit|Denied automatically/i.test(text))
    failures.push("the window says a review was hidden or denied automatically")
  return failures
}

/** `text` as a pattern that matches only itself. */
export function escapeRegExp(text) {
  return text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")
}

/**
 * Turn this window's gateway linking on or off, and reconnect the client.
 * The restart is owned by the window: the browser's next conversation read
 * is what says it came back, and that read is what keeps the connection
 * refusal off the console check. Background turns are held for it, as for
 * every other restart, and `run.restarts` counts it.
 */
export async function setWindowLinking(run, enabled) {
  await run.exclusive(() => linkingRestart(run, enabled))
}

async function linkingRestart(run, enabled) {
  let held = false
  await run.restartConsole.during(run.opened, async () => {
    let result
    for (let tries = 0; tries < 20; tries += 1) {
      try {
        result = await run.client.pairing.setLinking(enabled)
        break
      } catch (error) {
        if (!String(error).includes("pairing_busy") || tries === 19) throw error
        await sleep(500)
      }
    }
    if (result.applies !== "restarting") {
      held = true
      return true
    }
    run.restarts += 1
    run.client.close()
    if (!(await run.restartConsole.readable(60_000))) return false
    run.client = await connectClient(run.stack.gateway, INSTANCE, "panel")
    held = true
    return true
  })
  if (!held)
    throw new Error(`the window did not come back with linking ${enabled ? "on" : "off"}`)
}

export async function openDialog(page) {
  const open = page.locator('[data-slot="dialog-overlay"][data-state="open"]')
  if (await waitFor(async () => (await open.count()) === 0, 3_000)) return null
  return page
    .locator(
      '[role="dialog"][data-state="open"], [role="alertdialog"][data-state="open"]',
    )
    .first()
    .evaluate(
      (dialog) =>
        dialog.getAttribute("aria-label") ??
        dialog.querySelector('[data-slot="dialog-title"], h1, h2')?.textContent ??
        dialog.className,
    )
    .catch(() => "unnamed")
}

export async function openTeams(page) {
  if (!(await page.$(css.settings))) await page.keyboard.press(keys.settings)
  await page
    .locator(css.settingsCategory, { hasText: names.teams })
    .click({ timeout: 10_000 })
}
