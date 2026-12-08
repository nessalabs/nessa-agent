import {
  PUBLISHED_PATH,
  SAYS,
  STRESS,
} from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { basename } from "node:path"
import { createHash } from "node:crypto"
import { css } from "../lib/selectors.mjs"
import { publishedFiles } from "../lib/selectors/desktop.mjs"
import { log } from "../lib/cli.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { readWithReviews } from "../../../../scripts/conversation-smoke/reviews.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { prompt, send, settled } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "publishes",
  default: 1,
  what: "turns where the agent writes a file in its folder and publishes it twice with publish_file: the gateway's view keeps one entry under its name with the second bytes' digest, the window shows that one file's card, and a file outside the folder is refused outside_folder; then Delete in the Outputs ⋯ menu takes it out of Outputs, the gateway's view and the chat",
  after: 200,
}

export default async function publishStep(run, step, failures) {
  const text = prompt(run, STRESS.publish, step)
  const seen = await send(run, run.main.id, text, failures)
  const { turn, view } = await settled(
    run,
    run.main.id,
    seen,
    text,
    "completed",
    failures,
  )
  if (!turn) return
  const said = (turn.parts ?? []).map((part) => part.text ?? "").join("")
  const digest = (bytes) => `sha256:${createHash("sha256").update(bytes).digest("hex")}`
  const first = digest(`first ${text}\n`)
  const second = digest(`second ${text}\n`)
  const expected = `${SAYS.published}${first} | ${second} | held | outside_folder`
  if (!said.includes(expected)) {
    failures.push(`the publish turn said ${said.slice(0, 300)}, not ${expected}`)
    return
  }
  const name = basename(PUBLISHED_PATH)
  const kept = (view?.artifacts ?? []).filter((each) => each.name === name)
  if (kept.length !== 1 || kept[0].digest !== second)
    failures.push(
      `the gateway's view keeps ${JSON.stringify(kept)} under ${name}, not the second publish alone`,
    )
  const card = run.page.locator(publishedFiles.card(name))
  if (!(await waitFor(async () => (await card.count()) === 1, 10_000))) {
    failures.push(`the window shows ${await card.count()} card(s) for ${name}, not one`)
    return
  }
  log(`publish ${name} ${second}`)

  const page = run.page
  const until = (locator, state = "visible") =>
    locator
      .waitFor({ state, timeout: 15_000 })
      .then(() => true)
      .catch(() => false)
  await openStressConversation(page, run.main.id, run.main.title)
  await page.locator(css.focusedPane).locator("[data-chat-context-button]").click()
  const outputsRow = page
    .locator("[data-chat-details-card] .chat-context-output")
    .filter({ hasText: name })
    .locator(".chat-context-output-open")
  if (!(await until(outputsRow))) {
    failures.push(`the details card's Outputs does not list ${name} after a publish`)
    return
  }
  await outputsRow.click()
  const outputs = page.locator("[data-outputs-view]")
  const row = outputs.getByRole("treeitem", { name })
  if (!(await until(row))) {
    failures.push(`Outputs does not list ${name}`)
    return
  }
  await row.click()
  await page.locator('[data-slot="focus-view-menu-trigger"]').click()
  await page.locator('[data-output-action="delete"]').click()
  const confirm = page.locator('[data-delete-output-action="confirm"]')
  if (!(await until(confirm))) {
    failures.push("Delete in the Outputs menu asked nothing")
    return
  }
  await confirm.click()
  if (!(await until(row, "detached")))
    failures.push(`${name} is still in Outputs after Delete`)
  const gone = await waitFor(async () => {
    const after = await readWithReviews(run.client, run.main.id)
    return !(after.artifacts ?? []).some((each) => each.name === name)
  }, 15_000)
  if (!gone) failures.push(`the gateway's view still lists ${name} after Delete`)
  for (let press = 0; press < 3 && (await outputs.count()) > 0; press += 1) {
    await page.keyboard.press("Escape")
    await outputs.waitFor({ state: "detached", timeout: 1_000 }).catch(() => {})
  }
  if (!(await waitFor(async () => (await card.count()) === 0, 10_000)))
    failures.push(`the chat still shows ${name}'s card after Delete`)
  else log(`unpublish ${name}`)
}
