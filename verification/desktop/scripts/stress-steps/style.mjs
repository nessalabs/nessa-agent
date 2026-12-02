import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { composerControls, css, keys } from "../lib/selectors.mjs"
import { join } from "node:path"
import { log } from "../lib/cli.mjs"
import {
  openStressConversation,
  selectedStressConversation,
} from "../lib/stress-conversation.mjs"
import { pickChoice } from "../lib/settings-pages.mjs"
import { setTimeout as sleep } from "node:timers/promises"
import { waitFor } from "../lib/gateway-stack.mjs"
import { MAIN_CHANNEL, fold, prompt, send, settled } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "styles",
  default: 1,
  what: "times Threads in the default channel's settings are given the person's own words in the writer Your own opens (Cancel keeps nothing, saved only on Save, View shows them again): a new chat is told them, the main chat keeps the plain style it began with, and the choice is cleared after",
  after: 60,
}

/**
 * How agents talk, set in the default channel's settings (the Nessa
 * level): Threads take the person's own words, saved only on Save. A chat
 * started after it is told those words; the main chat, started before,
 * keeps Nessa's plain style, so its agent is not restarted by the change.
 * Only Claude's reply says its system prompt, so only there are the words
 * checked in what the agent was told.
 */
export default async function styleStep(run, step, failures) {
  const marker = `Style marker r${step.index} s${run.knobs.seed}: answer in one line.`
  const told = run.stack.agent === "claude"
  const close = async () => {
    const dialog = run.page.locator(css.channelSettingsDialog)
    for (let tries = 0; tries < 3 && (await dialog.count()) > 0; tries += 1) {
      await run.page.keyboard.press(keys.escape)
      await dialog.waitFor({ state: "detached", timeout: 2_000 }).catch(() => {})
    }
  }
  try {
    await run.page
      .locator(`${css.sidebar} nav`)
      .getByText(MAIN_CHANNEL, { exact: true })
      .first()
      .hover({ timeout: 15_000 })
    await run.page
      .locator(
        `${css.channelSettingsOpen}[data-channel-settings-open="gateway-conversations"]`,
      )
      .click({ timeout: 10_000 })
    const dialog = run.page.locator(css.channelSettingsDialog)
    // One sheet of one size on every page: moving between pages never
    // moves its edges.
    const box = async () => JSON.stringify(await dialog.boundingBox())
    // Pictures of the sheet for evidence, once its motion has settled.
    const shot = async (name, target = dialog) => {
      if (!run.evidence) return
      await sleep(300)
      await target
        .screenshot({ path: join(run.evidence, `style-${run.engine}-${name}.png`) })
        .catch((error) => log(`${name} screenshot: ${error.message.split("\n")[0]}`))
    }
    await where(dialog, failures, shot)
    const whereBox = await box()
    await dialog.locator('[data-channel-settings-tab="talk"]').click({ timeout: 10_000 })
    const control = dialog.locator('[data-reply-style="nessa"]')
    const threads = control.locator('[data-reply-style-role="thread"]')
    await threads.locator("[data-choice-trigger]:enabled").waitFor({ timeout: 10_000 })
    if ((await box()) !== whereBox)
      failures.push(
        `the settings sheet changed size between pages: ${whereBox} -> ${await box()}`,
      )
    // A role not on your own words has nothing to view.
    if ((await control.locator('[data-reply-style-view="thread"]').count()) > 0)
      failures.push("Threads offered View before it had words of its own")
    // Your own opens the writer, apart from the row, with the caret in its
    // field; Escape closes it, keeps nothing, and hands focus back to the
    // row's menu (the menu item that opened it is gone by then).
    const writer = run.page.locator('[data-reply-style-writer="thread"]')
    const field = writer.locator('[data-reply-style-text="thread"]')
    const focused = (target) =>
      target.evaluate((element) => element === element.ownerDocument.activeElement)
    const holdsFocus = (target, what) =>
      waitFor(() => focused(target).catch(() => false), 5_000).then((held) => {
        if (!held) failures.push(what)
      })
    await pickChoice(run.page, threads, "custom")
    await writer.waitFor({ timeout: 10_000 })
    await holdsFocus(field, "the writer opened without the caret in its field")
    await run.page.keyboard.type("Never saved.")
    await run.page.keyboard.press(keys.escape)
    await writer.waitFor({ state: "detached", timeout: 5_000 })
    await holdsFocus(
      threads.locator("[data-choice-trigger]"),
      "closing the writer left focus off the Threads menu",
    )
    if ((await run.client.replyStyle.read()).nessa.thread !== undefined)
      failures.push("closing the writer with Escape saved a style")
    await pickChoice(run.page, threads, "custom")
    await writer.locator('[data-reply-style-text="thread"]').fill(`  ${marker}  `)
    await shot("writer", writer)
    // Choosing "Your own" saves nothing until Save.
    const before = await run.client.replyStyle.read()
    if (before.nessa.thread?.mode === "custom")
      failures.push("choosing Your own saved before Save was pressed")
    await writer.locator('[data-reply-style-save="thread"]').click({ timeout: 10_000 })
    await writer.waitFor({ state: "detached", timeout: 10_000 })
    const saved = await waitFor(async () => {
      const read = await run.client.replyStyle.read()
      return (
        read.effective.thread.mode === "custom" && read.effective.thread.text === marker
      )
    }, 10_000)
    if (!saved)
      failures.push("the gateway never read back the Threads style as saved, trimmed")
    // Saved, the row is "Your own" with View, which opens the words saved.
    const shown = await waitFor(
      async () =>
        (await threads.locator("[data-choice-trigger]").getAttribute("data-choice")) ===
        "custom",
      10_000,
    )
    if (!shown) failures.push("the Threads row never showed Your own after Save")
    // View, from the keyboard: the writer opens on the words saved, and
    // Escape hands focus back to View.
    const view = control.locator('[data-reply-style-view="thread"]')
    await view.focus({ timeout: 10_000 })
    await run.page.keyboard.press("Enter")
    await holdsFocus(field, "View opened the writer without the caret in its field")
    const viewed = await field.inputValue({ timeout: 10_000 })
    if (viewed !== marker)
      failures.push(
        `View opened the writer on ${JSON.stringify(viewed)}, not the words saved`,
      )
    await run.page.keyboard.press(keys.escape)
    await writer.waitFor({ state: "detached", timeout: 5_000 })
    await holdsFocus(view, "closing the writer from View left focus off View")
    await shot("talk")
  } finally {
    await close()
  }
  // A new chat in the default channel is told the words.
  const text = prompt(run, STRESS.channel, step, " styled")
  await run.page.keyboard.press(keys.newSession)
  const home = run.page.locator(`${css.focusedPane} ${css.paneHome}`)
  await home.locator(css.field).waitFor({ timeout: 15_000 })
  await home.locator(css.field).fill(text)
  await home.getByRole(...composerControls.send).click({ timeout: 10_000 })
  const conversationId = await waitFor(
    () => selectedStressConversation(run.page, text),
    30_000,
  )
  if (!conversationId) {
    failures.push("the chat started after the style change was never listed")
  } else {
    run.checked.push(conversationId)
    const { view } = await settled(
      run,
      conversationId,
      new Set(),
      text,
      "completed",
      failures,
    )
    const reply = (view?.messages.find((each) => each.userText === text)?.parts ?? [])
      .filter((part) => part.kind === "text")
      .map((part) => part.text)
      .join("")
    if (told && !reply.includes(marker))
      failures.push(
        `the new chat was not told the Threads style: ${fold(reply.slice(0, 300))}`,
      )
    if (told && reply.includes("How to write to the person:"))
      failures.push("the new chat was told Nessa's plain style beside the person's own")
  }
  // The main chat started before: it keeps the plain style it began with.
  await openStressConversation(run.page, run.main.id, run.main.title)
  const again = prompt(run, STRESS.channel, step, " kept")
  const seen = await send(run, run.main.id, again, failures)
  const { view } = await settled(run, run.main.id, seen, again, "completed", failures)
  const kept = (view?.messages.find((each) => each.userText === again)?.parts ?? [])
    .filter((part) => part.kind === "text")
    .map((part) => part.text)
    .join("")
  if (told && kept.includes(marker))
    failures.push("a chat started before the change was told the new style")
  if (told && !kept.includes("How to write to the person:"))
    failures.push(
      `the main chat lost the plain style it began with: ${fold(kept.slice(0, 300))}`,
    )
  // Back to Nessa's plain style, as nothing chosen, for the steps after.
  const reset = await run.client.replyStyle.set("thread", undefined)
  if (reset.nessa.thread !== undefined || reset.effective.thread.mode !== "plain")
    failures.push(
      `clearing the Threads style read back ${JSON.stringify(reset.nessa.thread)}`,
    )
}

/**
 * A channel's Where it runs page: this Mac is ticked, Cloud box is offered
 * beside it, and no line says a switch is working. Ticking Cloud box would
 * switch the project for real, which the `projectPlace` step does. `shot`
 * keeps a picture of the sheet, for evidence.
 */
async function where(dialog, failures, shot = async () => {}) {
  await dialog.locator('[data-channel-settings-tab="where"]').click({ timeout: 10_000 })
  const here = dialog.locator('[data-channel-place="here"]')
  const cloud = dialog.locator('[data-channel-place="cloud"]')
  await here.waitFor({ timeout: 10_000 })
  if ((await here.getAttribute("aria-checked")) !== "true")
    failures.push("Where it runs did not tick this Mac")
  if ((await cloud.getAttribute("aria-checked")) !== "false")
    failures.push("Where it runs ticked Cloud box for a project on this Mac")
  if ((await dialog.locator("[data-channel-place-note]").count()) > 0)
    failures.push("Where it runs says a switch is working though none was picked")
  for (const gone of [
    "[data-channel-provider]",
    "[data-channel-box-action]",
    "[data-agent37-key]",
  ])
    if ((await dialog.locator(gone).count()) > 0)
      failures.push(`Where it runs still asks for ${gone}`)
  await shot("where")
}
