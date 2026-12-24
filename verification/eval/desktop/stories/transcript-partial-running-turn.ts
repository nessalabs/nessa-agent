import assert from "node:assert/strict"
import type { Locator, Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { createChatInWindow } from "../pages/workspace.ts"
import { sendText } from "../../src/client-steps.ts"

const PANE = "[data-pane-key]"
const CONVERSATION_DOCK = ".workspace-conversation .workspace-dock"
const PANE_ACTIONS = '[aria-label^="Pane Actions"]'
const MENU = '[role="menu"]'
const TRANSCRIPT = ".workspace-transcript"
const MESSAGE = ".workspace-message[data-role]"
const EARLIER_TURN_COUNT = 4
const TOOL_BUDGET_OVERFLOW = 136

async function chooseTranscriptView(
  page: Page,
  label: "Compact" | "Detailed",
  abort: AbortSignal,
): Promise<Locator> {
  const pane = page
    .locator(PANE)
    .filter({ has: page.locator(CONVERSATION_DOCK) })
    .first()
  await pane.locator(PANE_ACTIONS).click()
  const item = page.getByRole("menuitemradio", { name: label, exact: true })
  await item.waitFor()
  await item.click()
  const expected = label.toLowerCase()
  const transcript = pane.locator(TRANSCRIPT)
  await waitFor(
    async () => {
      if ((await transcript.count()) === 0) return null
      return transcript.getAttribute("data-transcript-view")
    },
    (value) => value === expected,
    abort,
    `transcript view to switch to ${expected}`,
  )
  await waitFor(
    () => page.locator(MENU).count(),
    (count) => count === 0,
    abort,
    "pane actions menu to close after picking transcript view",
  )
  return pane
}

async function openChatByRow(
  page: Page,
  conversationId: string,
  expectedText: string | undefined,
  abort: AbortSignal,
): Promise<Locator> {
  const row = chatRow(page, conversationId).first()
  await waitFor(
    () => row.count(),
    (count) => count > 0,
    abort,
    `chat row ${conversationId} to appear`,
  )
  await row.click()
  const pane = page
    .locator(PANE)
    .filter({ has: page.locator(CONVERSATION_DOCK) })
    .first()
  const transcript = pane.locator(TRANSCRIPT)
  await waitFor(
    () => transcript.count(),
    (count) => count > 0,
    abort,
    `transcript to mount for ${conversationId}`,
  )
  if (expectedText !== undefined) {
    await waitFor(
      () => transcript.getByText(expectedText).count(),
      (count) => count > 0,
      abort,
      `chat ${conversationId} to show ${expectedText}`,
    )
  }
  return transcript
}

async function readUserLines(transcript: Locator): Promise<string[]> {
  if ((await transcript.count()) === 0) return []
  return transcript
    .locator(`${MESSAGE}[data-role="user"]`)
    .evaluateAll((nodes) =>
      nodes.map((node) => ((node as HTMLElement).innerText ?? "").trim().split("\n")[0]),
    )
}

async function wheelUpUntilFirstTurn(
  page: Page,
  transcript: Locator,
  firstPrompt: string,
  abort: AbortSignal,
  label: string,
): Promise<void> {
  const box = await transcript.boundingBox()
  assert.ok(box, `transcript bounding box available for ${label}`)
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
  await waitFor(
    async () => {
      if ((await transcript.count()) === 0) return false
      const lines = await readUserLines(transcript)
      const unread = await transcript.getAttribute("data-older-unread")
      if (lines.includes(firstPrompt) && unread === null) return true
      await page.mouse.wheel(0, -1_600)
      return false
    },
    (reached) => reached,
    abort,
    label,
  )
}

export default story(
  {
    rule: "TRANSCRIPT-003",
    scenario: "partial-running-turn-keeps-earlier-turns-in-compact-and-detailed",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const windowHandle = await people.owner.window("chromium")
    const { page } = windowHandle

    await page.setViewportSize({ width: 1280, height: 760 })

    const otherReply = "Other pane item ready."
    const otherChatId = await createChatInWindow(
      page,
      client,
      agent,
      "Open another chat to switch away to",
      otherReply,
      abort,
    )

    const earlierPrompts: string[] = []
    const firstPrompt = "Earlier turn 1 before long tool run"
    const firstReply = "Earlier reply 1 with enough text to occupy transcript space."
    earlierPrompts.push(firstPrompt)
    const chatId = await createChatInWindow(
      page,
      client,
      agent,
      firstPrompt,
      firstReply,
      abort,
    )

    for (let turn = 2; turn <= EARLIER_TURN_COUNT; turn += 1) {
      const prompt = `Earlier turn ${turn} before long tool run`
      const reply = [
        `Earlier reply ${turn}.`,
        "",
        `Detail line A for earlier turn ${turn} so the transcript scrolls.`,
        `Detail line B for earlier turn ${turn} so the transcript scrolls.`,
      ].join("\n")
      earlierPrompts.push(prompt)
      await agent.queueTurn({
        steps: [{ do: "text", chunks: [reply] }, { do: "end" }],
      })
      await sendText(client, chatId, prompt)
      await waitFor(
        async () => {
          const view = await client.calls.sessions.get({ conversationId: chatId })
          return (
            view.messages.length >= turn &&
            view.messages.at(-1)?.userText === prompt &&
            view.messages.at(-1)?.status === "completed"
          )
        },
        (done) => done,
        abort,
        `earlier turn ${turn} to complete`,
      )
    }

    const runningPrompt = "Run more tools than fit in one gateway view"
    const toolSteps = Array.from({ length: TOOL_BUDGET_OVERFLOW }, (_, index) => ({
      do: "tool" as const,
      title: `inspect_step_${index + 1}`,
      rawInput: { step: index + 1 },
    }))
    await agent.queueTurn({
      steps: [...toolSteps, { do: "wait-cancel" }],
    })

    const pane = page
      .locator(PANE)
      .filter({ has: page.locator(CONVERSATION_DOCK) })
      .first()
    const field = pane.getByRole("textbox", { name: "Message" }).first()
    await field.fill(runningPrompt)
    await pane.getByRole("button", { name: "Send" }).first().click()

    await waitFor(
      async () => {
        const view = await client.calls.sessions.get({ conversationId: chatId })
        const only = view.messages[0]
        return (
          view.earlier === true &&
          view.messages.length === 1 &&
          only?.status === "running" &&
          only.startsAt !== undefined
        )
      },
      (trimmed) => trimmed,
      abort,
      "gateway view to start partway through the running tool-heavy turn",
    )

    for (const mode of ["Compact", "Detailed"] as const) {
      await openChatByRow(page, chatId, undefined, abort)
      await chooseTranscriptView(page, mode, abort)
      await openChatByRow(page, otherChatId, otherReply, abort)

      await page.reload()
      await openChatByRow(page, otherChatId, otherReply, abort)
      const transcript = await openChatByRow(page, chatId, undefined, abort)

      await waitFor(
        async () =>
          (await transcript.getAttribute("data-transcript-view")) === mode.toLowerCase(),
        (matched) => matched,
        abort,
        `transcript view to stay ${mode} after reload`,
      )

      await wheelUpUntilFirstTurn(
        page,
        transcript,
        earlierPrompts[0],
        abort,
        `${mode}: scrolling up to reach the first earlier turn`,
      )

      const drawnUsers = await readUserLines(transcript)
      assert.ok(
        drawnUsers.includes(earlierPrompts[0]),
        `${mode}: expected first earlier turn in ${JSON.stringify(drawnUsers)}`,
      )
      assert.equal(
        await transcript.getAttribute("data-older-unread"),
        null,
        `${mode}: unread head and earlier runs cleared`,
      )
    }

    const activePane = page
      .locator(PANE)
      .filter({ has: page.locator(CONVERSATION_DOCK) })
      .first()
    const stopButton = activePane.getByRole("button", { name: "Stop" }).first()
    await stopButton.waitFor({ state: "visible" })
    await stopButton.click()
    await waitFor(
      async () => {
        const view = await client.calls.sessions.get({ conversationId: chatId })
        return view.messages.at(-1)?.status === "cancelled"
      },
      (stopped) => stopped,
      abort,
      "running tool-heavy turn to cancel after Stop",
    )

    assert.deepEqual(windowHandle.errors(), [])
  },
)
