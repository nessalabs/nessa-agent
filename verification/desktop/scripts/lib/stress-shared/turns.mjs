import { SAYS, STRESS } from "../../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { chatIdentityTexts, selectedStressConversation } from "../stress-conversation.mjs"
import { composerControls, css } from "../selectors.mjs"
import { waitFor } from "../gateway-stack.mjs"
import { setTimeout as sleep } from "node:timers/promises"
import { dock, fold, prompt, send, settled } from "../stress-shared.mjs"

export const stopShown = (page, ms = 15_000) =>
  dock(page)
    .getByRole(...composerControls.stop)
    .waitFor({ timeout: ms })
    .then(() => true)
    .catch(() => false)

export const sendShown = (page, ms = 15_000) =>
  dock(page)
    .getByRole(...composerControls.send)
    .waitFor({ timeout: ms })
    .then(() => true)
    .catch(() => false)

export async function awaitThread(run, step, parentId, failures, extra = "") {
  const text = prompt(run, STRESS.await, step, extra)
  const seen = await send(run, parentId, text, failures)
  const { turn } = await settled(run, parentId, seen, text, "completed", failures)
  if (!turn) return undefined
  const said = (turn.parts ?? []).map((part) => part.text ?? "").join("")
  const found = new RegExp(`${SAYS.awaited}([0-9a-f-]+): (.*)`, "s").exec(said)
  if (!found) {
    failures.push(`the await turn did not say what it waited for: ${said.slice(0, 160)}`)
    return undefined
  }
  const agentReply = `${SAYS.echo}Agent-authored input`
  if (
    !found[2].startsWith(agentReply) ||
    !found[2].includes(`${STRESS.reply} awaited by the parent`)
  )
    failures.push(
      `one subscribe call did not return the thread's reply: ${found[2].slice(0, 160)}`,
    )
  const expected = fold(`${SAYS.awaited}${found[1]}: ${found[2]}`)
  const shown = await waitFor(async () => {
    const lines = await run.page
      .locator(`${css.focusedPane} .workspace-message[data-role="agent"] p:visible`)
      .evaluateAll(chatIdentityTexts)
    return lines.some((line) => fold(line) === expected)
  }, 30_000)
  if (!shown)
    failures.push(
      `the window does not show the exact awaited chat identity and reply: ${expected}`,
    )

  await sleep(3_000)
  const view = await run.client.conversation.read(parentId)
  if (
    view.messages.some(
      (each) =>
        !seen.has(each.executionId) &&
        each.userText.startsWith(STRESS.report) &&
        each.userText.includes(found[1]),
    )
  )
    failures.push("a report followed the reply the agent already took with subscribe")
  return found[1]
}

export async function talkInChannel(run, step, channel, failures, notes, attached = []) {
  const text = prompt(run, STRESS.channel, step, ` ${channel.name}`)
  const home = run.page.locator(`${css.focusedPane} ${css.paneHome}`)
  await home.locator(css.field).waitFor({ timeout: 15_000 })
  await home.locator(css.field).fill(text)
  await home.getByRole(...composerControls.send).click({ timeout: 10_000 })
  const conversationId = await waitFor(
    () => selectedStressConversation(run.page, text),
    30_000,
  )
  if (!conversationId) {
    failures.push(`the first message in ${channel.name} was never listed`)
    return undefined
  }
  run.checked.push(conversationId)
  const { view } = await settled(
    run,
    conversationId,
    new Set(),
    text,
    "completed",
    failures,
  )
  const { conversations } = await run.client.conversation.list({})
  const summary = conversations.find((each) => each.conversationId === conversationId)
  if (summary?.channelId !== channel.channelId)
    failures.push(
      `the conversation started in ${channel.name} is in ${summary?.channelId ?? "no channel"}`,
    )
  const reply = (view?.messages.find((each) => each.userText === text)?.parts ?? [])
    .filter((part) => part.kind === "text")
    .map((part) => part.text)
    .join("")
  if (!reply.includes(`${SAYS.channel}${channel.folder}\n`))
    failures.push(
      `the agent in ${channel.name} did not work in ${channel.folder}: ${fold(reply.slice(0, 300))}`,
    )
  if (notes && run.stack.agent === "claude" && !reply.includes(notes))
    failures.push(`the agent in ${channel.name} was not told the channel's notes`)
  for (const path of run.stack.agent === "claude" ? attached : [])
    if (!reply.includes(path))
      failures.push(`the agent in ${channel.name} was not told of ${path}`)

  const heading = run.page.locator(`${css.focusedPane} .workspace-heading`)
  const quiet = await waitFor(
    async () =>
      (await heading.count()) === 1 &&
      (await heading.locator("p").count()) === 0 &&
      (await heading.locator("[data-workspace-place]").count()) === 0,
    10_000,
  )
  if (!quiet)
    failures.push(
      `the chat in ${channel.name} says more than its title: ${(await heading.count()) ? await heading.innerText() : "no heading"}`,
    )
  return conversationId
}

export async function followedOnce(run, conversationId) {
  let seen
  let lost
  const first = new Promise((resolve, reject) => ((seen = resolve), (lost = reject)))
  const opening = run.client.subscriptions.view(conversationId, {
    view: (each) => seen(each.view),
    ended: (end) => lost(new Error(`the view ended ${end.reason}`)),
  })
  try {
    return await Promise.race([
      first,
      opening.then(() => first),
      sleep(15_000).then(() => {
        throw new Error("no view frame in 15 s")
      }),
    ])
  } finally {
    const subscription = await opening.catch(() => null)
    await subscription?.close().catch(() => {})
  }
}
