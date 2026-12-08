import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { composerControls, css, keys } from "../lib/selectors.mjs"
import { join } from "node:path"
import {
  openStressConversation,
  selectedStressConversation,
} from "../lib/stress-conversation.mjs"
import { pickChoice } from "../lib/settings-pages.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { fold, makeChannel, prompt, send, settled } from "../lib/stress-shared.mjs"
import { talkInChannel } from "../lib/stress-shared/turns.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "coordinators",
  default: 1,
  what: "times a channel is made with its coordinator on (the first chat is its coordinator, told its job), switched off in its settings (a new chat there is an ordinary thread), and on again (the same coordinator chat); and one is made with it off. Then the built-in Conversations channel: its own coordinator listed first, told its job, switched off and on in its settings",
  after: 70,
}

/**
 * A channel's coordinator, switched in its settings at any time. Made with
 * it on, the channel's first chat is its coordinator, and (said only in
 * Claude's reply) it is told its job. Off, the channel keeps that chat but
 * no longer opens at it: a new chat there is an ordinary thread, told no
 * job. On again, it is the same coordinator chat, pinned as the first row of
 * the channel's list above newer threads. A channel made with it
 * off says so, and still names the main chat it would have.
 */
export default async function coordinatorStep(run, step, failures) {
  const told = run.stack.agent === "claude"
  const job = "You are this channel's coordinator."
  const replyTo = (view, text) =>
    (view?.messages.find((each) => each.userText === text)?.parts ?? [])
      .filter((part) => part.kind === "text")
      .map((part) => part.text)
      .join("")
  const listedNow = async (channelId) =>
    (await run.client.channels.list()).channels.find(
      (each) => each.channelId === channelId,
    )
  const dialog = run.page.locator(css.channelSettingsDialog)
  const close = async () => {
    for (let tries = 0; tries < 3 && (await dialog.count()) > 0; tries += 1) {
      await run.page.keyboard.press(keys.escape)
      await dialog.waitFor({ state: "detached", timeout: 2_000 }).catch(() => {})
    }
  }
  const switchTo = async (made, on) => {
    try {
      await run.page
        .locator(`${css.sidebar} nav`)
        .getByText(made.name, { exact: true })
        .first()
        .hover({ timeout: 15_000 })
      // The window names Conversations by its own id, a made channel by the gateway's.
      const shown = made.windowId ?? made.channelId
      await run.page
        .locator(`${css.channelSettingsOpen}[data-channel-settings-open="${shown}"]`)
        .click({ timeout: 10_000 })
      const control = dialog.locator(`[data-channel-coordinator="${shown}"]`)
      await control.locator("[data-choice-trigger]:enabled").waitFor({ timeout: 10_000 })
      await pickChoice(run.page, control, on ? "on" : "off")
      const switched = await waitFor(
        async () => (await control.getAttribute("data-coordinator-on")) === String(on),
        10_000,
      )
      if (!switched)
        failures.push(
          `the channel settings never showed the coordinator ${on ? "on" : "off"}`,
        )
      if (run.evidence)
        await run.page.screenshot({
          path: join(
            run.evidence,
            `coordinator-${run.engine}-${made.windowId ? "conversations-" : ""}${on ? "on" : "off"}.png`,
          ),
        })
    } finally {
      await close()
    }
    const now = await waitFor(async () => {
      const listed = await listedNow(made.channelId)
      return listed?.coordinatorOn === on ? listed : null
    }, 10_000)
    if (!now)
      failures.push(`the gateway never listed the coordinator ${on ? "on" : "off"}`)
    else if (now.coordinatorConversationId !== made.coordinatorConversationId)
      failures.push(
        `switching the coordinator ${on ? "on" : "off"} changed its chat from ${made.coordinatorConversationId} to ${now.coordinatorConversationId}`,
      )
    return now
  }
  // The list's first row, and its group, while the channel is shown.
  const pinnedCheck = async (made, on) => {
    await run.page
      .locator(`${css.sidebar} nav`)
      .getByText(made.name, { exact: true })
      .first()
      .click({ timeout: 15_000 })
    const top = async () => {
      const row = run.page.locator("[data-list-group] [data-session-row]").first()
      if ((await row.count()) === 0) return null
      return {
        id: await row.getAttribute("data-session-row"),
        group: await row.evaluate((node) =>
          node.closest("[data-list-group]")?.getAttribute("data-list-group"),
        ),
      }
    }
    const pinned = await waitFor(async () => {
      const first = await top()
      const at =
        first?.id === made.coordinatorConversationId && first.group === "coordinator"
      return at === on ? first : null
    }, 10_000)
    if (!pinned)
      failures.push(
        on
          ? `the coordinator is not the list's first row, in its own group: ${JSON.stringify(await top())}`
          : `the list still pins the coordinator while it is off`,
      )
  }
  try {
    const made = await makeChannel(run, failures, {
      name: `stress-coord-r${step.index}-s${run.knobs.seed}`,
    })
    if (made) {
      // Before a word is said the coordinator is already the list's first
      // row, under its own label, and opening it goes to its chat: from an
      // ordinary new session, back to the coordinator's first message.
      const start = run.page.locator(
        `[data-list-group="coordinator"] [data-coordinator-start="${made.coordinatorConversationId}"]`,
      )
      const offered = await waitFor(
        async () =>
          (await start.count()) === 1 &&
          (await run.page
            .locator("[data-list-group]")
            .first()
            .getAttribute("data-list-group")) === "coordinator",
        10_000,
      )
      if (!offered)
        failures.push(
          "a channel with a coordinator does not list it first before its first message",
        )
      else {
        // Made with it on, the channel opened at its coordinator's chat:
        // read here, before anything below opens it again.
        const opened = await waitFor(
          async () => (await start.getAttribute("aria-selected")) === "true",
          5_000,
        )
        if (!opened)
          failures.push(
            "a channel made with a coordinator did not open at its coordinator's chat",
          )
        await run.page.keyboard.press(keys.newSession)
        const left = await waitFor(
          async () => (await start.getAttribute("aria-selected")) === "false",
          5_000,
        )
        if (!left)
          failures.push("a new session did not take the pane from the coordinator's chat")
        else {
          await start.click({ timeout: 10_000 })
          const back = await waitFor(
            async () => (await start.getAttribute("aria-selected")) === "true",
            5_000,
          )
          if (!back) failures.push("the coordinator's row did not open its chat")
        }
        if (run.evidence)
          await run.page.screenshot({
            path: join(run.evidence, `coordinator-${run.engine}-start.png`),
          })
      }
      // Made with it on, the channel opens at its coordinator's chat.
      const first = await talkInChannel(run, step, made, failures)
      // Its own row then, in the same place; the offer to start it is gone.
      if (first && (await start.count()) > 0)
        failures.push("the coordinator is still offered to start after its first message")
      if (first && first !== made.coordinatorConversationId)
        failures.push(
          `the first chat in a channel with a coordinator is ${first}, not its coordinator ${made.coordinatorConversationId}`,
        )
      if (first && told) {
        const view = await run.client.conversation.read(first)
        const reply = (view?.messages ?? [])
          .flatMap((each) => each.parts ?? [])
          .filter((part) => part.kind === "text")
          .map((part) => part.text)
          .join("")
        if (!reply.includes(job))
          failures.push(
            `the coordinator was not told its job: ${fold(reply.slice(0, 300))}`,
          )
      }
      // Off: a new chat in the channel is an ordinary thread, told no job.
      if (await switchTo(made, false)) {
        const text = prompt(run, STRESS.channel, step, " without a coordinator")
        await run.page.keyboard.press(keys.newSession)
        const home = run.page.locator(`${css.focusedPane} ${css.paneHome}`)
        await home.locator(css.field).waitFor({ timeout: 15_000 })
        await home.locator(css.field).fill(text)
        await home.getByRole(...composerControls.send).click({ timeout: 10_000 })
        const thread = await waitFor(
          () => selectedStressConversation(run.page, text),
          30_000,
        )
        if (!thread)
          failures.push("the chat started with the coordinator off was never listed")
        else {
          run.checked.push(thread)
          if (thread === made.coordinatorConversationId)
            failures.push(
              "a new chat with the coordinator off opened the coordinator's chat",
            )
          const { view } = await settled(
            run,
            thread,
            new Set(),
            text,
            "completed",
            failures,
          )
          const { conversations } = await run.client.conversation.list({})
          const summary = conversations.find((each) => each.conversationId === thread)
          if (summary?.channelId !== made.channelId)
            failures.push(
              `the chat started with the coordinator off is in ${summary?.channelId ?? "no channel"}`,
            )
          if (told && replyTo(view, text).includes(job))
            failures.push(
              "a thread started with the coordinator off was told the coordinator's job",
            )
        }
        // Off, it is an ordinary row: no Coordinator group in the list.
        await pinnedCheck(made, false)
        // On again: the same coordinator chat, which still answers.
        if (await switchTo(made, true)) {
          // Pinned at the top of the list, above the newer thread.
          await pinnedCheck(made, true)
          await openStressConversation(run.page, made.coordinatorConversationId)
          const again = prompt(run, STRESS.channel, step, " coordinator again")
          const seen = await send(run, made.coordinatorConversationId, again, failures)
          await settled(
            run,
            made.coordinatorConversationId,
            seen,
            again,
            "completed",
            failures,
          )
        }
      }
    }
    // Made with it off: it says so and still names the chat it would have.
    const quiet = await makeChannel(run, failures, {
      name: `stress-quiet-r${step.index}-s${run.knobs.seed}`,
      coordinator: false,
    })
    if (quiet && !quiet.coordinatorConversationId)
      failures.push("a channel made without a coordinator names no main chat to turn on")
    // The built-in Conversations channel has the person's own coordinator,
    // on from the start: listed first before a word is said, told its job
    // once started, and switched off and on in its settings as a made
    // channel's is, keeping the same chat. Chats already there stay
    // ordinary threads below it.
    const builtIn = await listedNow("default")
    if (!builtIn?.coordinatorOn || !builtIn.coordinatorConversationId)
      failures.push(
        `Conversations is listed without its coordinator on: ${JSON.stringify(builtIn)}`,
      )
    else {
      const conversations = {
        ...builtIn,
        windowId: "gateway-conversations",
      }
      const main = conversations.coordinatorConversationId
      await run.page
        .locator(`${css.sidebar} nav`)
        .getByText("Conversations", { exact: true })
        .first()
        .click({ timeout: 15_000 })
      const begun = run.page.locator(
        `[data-list-group="coordinator"] [data-session-row="${main}"]`,
      )
      const start = run.page.locator(
        `[data-list-group="coordinator"] [data-coordinator-start="${main}"]`,
      )
      const offered = await waitFor(
        async () =>
          ((await start.count()) === 1 || (await begun.count()) > 0) &&
          (await run.page
            .locator("[data-list-group]")
            .first()
            .getAttribute("data-list-group")) === "coordinator",
        10_000,
      )
      if (!offered) failures.push("Conversations does not list its coordinator first")
      if (run.evidence)
        await run.page.screenshot({
          path: join(run.evidence, `coordinator-${run.engine}-conversations.png`),
        })
      // Earlier chats there are still threads, below the coordinator.
      const { conversations: listed } = await run.client.conversation.list({})
      const own = listed.find((each) => each.conversationId === run.main.id)
      if (run.main.id === main || (own && own.channelId !== undefined))
        failures.push(
          "the run's own chat in Conversations is no longer an ordinary thread",
        )
      if ((await start.count()) === 1) {
        await start.click({ timeout: 10_000 })
        const text = prompt(run, STRESS.channel, step, " Conversations coordinator")
        const home = run.page.locator(`${css.focusedPane} ${css.paneHome}`)
        await home.locator(css.field).waitFor({ timeout: 15_000 })
        await home.locator(css.field).fill(text)
        await home.getByRole(...composerControls.send).click({ timeout: 10_000 })
        const opened = await waitFor(
          () => selectedStressConversation(run.page, text),
          30_000,
        )
        if (opened !== main)
          failures.push(
            `the first message to Conversations' coordinator went to ${opened}, not ${main}`,
          )
        else {
          run.checked.push(main)
          const { view } = await settled(
            run,
            main,
            new Set(),
            text,
            "completed",
            failures,
          )
          if (told && !replyTo(view, text).includes(job))
            failures.push("Conversations' coordinator was not told its job")
        }
      }
      if (await switchTo(conversations, false)) {
        await pinnedCheck(conversations, false)
        if (await switchTo(conversations, true)) await pinnedCheck(conversations, true)
      }
    }
  } finally {
    await run.page
      .locator(`${css.sidebar} nav`)
      .getByText("Conversations", { exact: true })
      .first()
      .click({ timeout: 10_000 })
      .catch(() => {})
    await openStressConversation(run.page, run.main.id, run.main.title)
  }
}
