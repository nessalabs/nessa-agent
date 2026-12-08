import {
  SAYS,
  STRESS,
  issueSaid,
} from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { CHANGE_GUIDE } from "../../../../scripts/mcp-test-server/scenarios/stress/turns.mjs"
import { css } from "../lib/selectors.mjs"
import { join } from "node:path"
import { lstatSync, mkdtempSync, readFileSync, readdirSync, writeFileSync } from "node:fs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { randomUUID } from "node:crypto"
import { spawnSync } from "node:child_process"
import { waitFor } from "../lib/gateway-stack.mjs"
import { explain, prompt, settled, titleOf } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "changes",
  default: 1,
  what: "change review against a real git repository in a channel's folder: the person reads the listing and a file's two sides in ranges, the agent reads the same change with read_changes and writes a guide with set_change_guide at that version, the guide reads back for the root, an edit makes that version stale, and .git is byte-identical after; in the window the card's Changes row opens Changes on Overview with the stale-guide line, Diff opens with its sidebar hidden and draws a side read in ranges, and a Reviewed mark holds until the file changes on disk",
  after: 190,
}

/**
 * changes: change review against a real git repository in a channel's
 * folder: the person's listing and ranged file reads, the
 * agent's read_changes and set_change_guide, the guide read
 * back for the root, a stale version refused after an edit,
 * and .git byte-identical after. In the window, the card's
 * Changes row opens Changes on Overview with the stale-guide
 * line; Diff opens with its sidebar hidden, draws a side read
 * in ranges and counts a Reviewed mark that holds until the
 * file changes on disk
 */
export default async function changesStep(run, step, failures) {
  await changeReview(run, step, failures)
}

/**
 * Change review (#1568) against a real repository: a channel whose folder is
 * a fresh git repository with one edit and one new file. The person reads
 * the listing and both sides of a file in ranges; the agent reads the same
 * change with `read_changes` and writes a guide with `set_change_guide` at
 * the version it read; the person reads the guide back for that root. An
 * edit afterwards makes the old version stale. Nothing writes into `.git`.
 */
async function changeReview(run, step, failures) {
  const repository = mkdtempSync(join(run.stack.scratch, "changes-"))
  const git = (...args) => {
    const ran = spawnSync("git", ["-c", "init.defaultBranch=main", ...args], {
      cwd: repository,
      env: {
        ...process.env,
        GIT_AUTHOR_NAME: "stress",
        GIT_AUTHOR_EMAIL: "stress@example.com",
        GIT_COMMITTER_NAME: "stress",
        GIT_COMMITTER_EMAIL: "stress@example.com",
      },
      encoding: "utf8",
    })
    if (ran.status !== 0) throw new Error(`git ${args.join(" ")}: ${ran.stderr}`)
  }
  git("init", "-q")
  writeFileSync(join(repository, "a.txt"), "one\n")
  git("add", ".")
  git("-c", "commit.gpgsign=false", "commit", "-qm", "base")
  writeFileSync(join(repository, "a.txt"), "one\ntwo\n")
  writeFileSync(join(repository, "new.txt"), "new\n")
  const gitBefore = treeBytes(join(repository, ".git"))
  let made
  try {
    made = await run.client.wire.request("channel.create", {
      requestId: `stress-changes-${run.knobs.seed}-${step.index}`,
      name: `Changes r${step.index}`,
      folder: repository,
      agent: run.stack.agent,
      model: run.stack.profile.model,
      coordinator: false,
    })
  } catch (error) {
    failures.push(`channel.create on a repository folder was refused: ${explain(error)}`)
    return
  }
  const conversationId = randomUUID()
  run.checked.push(conversationId)
  run.failureConversationId = conversationId
  await run.client.conversation.create({
    conversationId,
    agent: run.stack.agent,
    channelId: made.channel.channelId,
  })
  const listed = await run.client.changes.read({ conversationId }).catch((error) => {
    failures.push(`changes.read was refused: ${explain(error)}`)
    return null
  })
  if (!listed) return
  const rows = listed.files ?? []
  const row = (path) => rows.find((each) => each.path === path)
  if (
    listed.state !== "ready" ||
    row("a.txt")?.status !== "modified" ||
    row("new.txt")?.status !== "added" ||
    rows.length !== 2
  )
    failures.push(`changes.read listed ${JSON.stringify(listed)}`)
  const side = async (path, which) => {
    const found = row(path)
    let bytes = Buffer.alloc(0)
    for (;;) {
      const range = await run.client.changes.file({
        conversationId,
        version: listed.version,
        path,
        side: which,
        oldBlob: found?.oldBlob ?? null,
        newBlob: found?.newBlob ?? null,
        offset: bytes.length,
        maxBytes: 3,
      })
      if (range.state !== "ready") return range.state
      bytes = Buffer.concat([bytes, Buffer.from(range.data ?? "", "base64")])
      if (bytes.length >= (range.size ?? 0)) return bytes.toString("utf8")
    }
  }
  const sides = await Promise.all([side("a.txt", "old"), side("a.txt", "new")]).catch(
    (error) => {
      failures.push(`changes.file was refused: ${explain(error)}`)
      return []
    },
  )
  if (sides.length && (sides[0] !== "one\n" || sides[1] !== "one\ntwo\n"))
    failures.push(`a.txt read back as ${JSON.stringify(sides)}`)
  const text = prompt(run, STRESS.changes, step)
  await run.client.conversation.submit(
    run.client.conversation.prepare(conversationId, text),
  )
  const { turn } = await settled(
    run,
    conversationId,
    new Set(),
    text,
    "completed",
    failures,
  )
  const said = issueSaid(
    (turn?.parts ?? []).map((part) => part.text ?? "").join(""),
    SAYS.changes,
  )
  if (said?.listed?.version !== listed.version || said?.listed?.files?.length !== 2)
    failures.push(`read_changes answered ${JSON.stringify(said?.listed)}`)
  if (said?.guided?.stored !== true)
    failures.push(`set_change_guide answered ${JSON.stringify(said?.guided)}`)
  const kept = await run.client.changes.guideRead({ conversationId }).catch((error) => {
    failures.push(`changes.guide.read was refused: ${explain(error)}`)
    return null
  })
  if (
    kept !== null &&
    (kept?.root !== listed.root ||
      kept?.version !== listed.version ||
      kept?.guide?.overview?.title !== CHANGE_GUIDE.overview.title)
  )
    failures.push(`changes.guide.read answered ${JSON.stringify(kept)}`)
  writeFileSync(join(repository, "a.txt"), "one\ntwo\nthree\n")
  const stale = await run.client.changes
    .guideSet({ conversationId, version: listed.version, guide: CHANGE_GUIDE })
    .then(
      () => "stored",
      (error) => error?.code ?? explain(error),
    )
  if (stale !== "guide_stale")
    failures.push(`a guide for the version before an edit answered ${stale}`)
  await changesInWindow(run, conversationId, made.channel.name, repository, failures)
  const gitAfter = treeBytes(join(repository, ".git"))
  if (gitAfter !== gitBefore) failures.push("reading the change wrote into .git")
}

async function changesInWindow(run, conversationId, channel, repository, failures) {
  const page = run.page
  const project = (name) =>
    page
      .locator(`${css.sidebar} nav`)
      .getByText(name, { exact: true })
      .first()
      .click({ timeout: 15_000 })
  try {
    await project(channel)
    await reviewInWindow(run, conversationId, repository, failures)
  } finally {
    await project("Conversations").catch(() => {})
    await openStressConversation(page, run.main.id, run.main.title)
  }
}

async function reviewInWindow(run, conversationId, repository, failures) {
  const page = run.page
  const until = (locator, state = "visible") =>
    locator
      .waitFor({ state, timeout: 15_000 })
      .then(() => true)
      .catch(() => false)
  await openStressConversation(page, conversationId, await titleOf(run, conversationId))
  const pane = page.locator(css.focusedPane)
  const card = page.locator('[data-chat-details-card][data-state="open"]')
  const view = page.locator("[data-changes-view]")
  const progress = view.locator('[data-slot="changes-view-progress"]')
  const openFromCard = async () => {
    await pane.locator("[data-chat-context-button]").click()
    if (!(await until(card))) {
      failures.push("Chat details did not open its card")
      return false
    }
    const row = card.locator('[data-chat-context-open="changes"]')
    if (!(await until(row))) {
      failures.push("the card has no Changes row for a chat in a repository")
      return false
    }
    const words = await row.textContent()
    if (!words?.includes("main") || !words.includes("+3"))
      failures.push(`the card's Changes row says ${JSON.stringify(words)}`)
    await row.click()
    if (!(await until(view))) {
      failures.push("the Changes row did not open Changes in the focus view")
      return false
    }
    if (!(await until(card, "detached")))
      failures.push("the card stayed open once Changes opened")
    return true
  }
  if (!(await openFromCard())) return
  if ((await view.getAttribute("data-changes-mode")) !== "overview")
    failures.push("Changes did not open on Overview")
  if (!(await until(view.getByText("Written for an earlier version of this change"))))
    failures.push("Overview does not say the guide was written for an earlier version")
  const diff = async () => {
    await view
      .locator('[aria-label="Review mode"]')
      .getByText("Diff", { exact: true })
      .click()
    return until(page.locator('[data-changes-view][data-changes-mode="diff"]'))
  }
  if (!(await diff())) {
    failures.push("Diff did not open")
    return
  }
  const sidebar = await page
    .locator('[data-changes-view] [data-slot="focus-view-surface"]')
    .getAttribute("data-sidebar", { timeout: 15_000 })
    .catch(() => null)
  if (sidebar !== "hidden")
    failures.push(
      `Diff opened with its sidebar ${sidebar ?? "unmeasured"}, not hidden, the first time`,
    )
  const file = view.locator('[data-slot="diff-file"][data-path="a.txt"]')
  if (!(await until(file.getByText("three", { exact: true }).first())))
    failures.push("Diff did not draw a.txt's new side read from the gateway")
  const counted = async (want) =>
    waitFor(async () => ((await progress.textContent()) === want ? true : null), 15_000)
  if (!(await counted("0/2")))
    failures.push(`Diff counts ${await progress.textContent()} reviewed, not 0/2`)
  await file
    .locator('input[type="checkbox"], [role="checkbox"]')
    .first()
    .click({ timeout: 15_000 })
  if (!(await counted("1/2")))
    failures.push(`ticking Reviewed counts ${await progress.textContent()}, not 1/2`)
  await page.keyboard.press("Escape")
  if (!(await until(view, "detached"))) {
    failures.push("Escape did not close Changes")
    return
  }
  if (!(await openFromCard()) || !(await diff())) return
  if (!(await counted("1/2")))
    failures.push("the Reviewed mark did not hold while a.txt stayed the same")
  await page.keyboard.press("Escape")
  await until(view, "detached")
  writeFileSync(join(repository, "a.txt"), "one\ntwo\nfour\n")
  if (!(await openFromCard()) || !(await diff())) return
  if (!(await counted("0/2")))
    failures.push("the Reviewed mark stayed once a.txt changed on disk")
  await page.keyboard.press("Escape")
  if (!(await until(view, "detached"))) failures.push("Escape did not close Changes")
}

/** Every file under `folder` with its bytes, as one string to compare. */
function treeBytes(folder) {
  const out = []
  const walk = (at) => {
    for (const name of readdirSync(at).sort()) {
      const path = join(at, name)
      if (lstatSync(path).isDirectory()) walk(path)
      else out.push(`${path}\0${readFileSync(path).toString("base64")}`)
    }
  }
  walk(folder)
  return out.join("\n")
}
