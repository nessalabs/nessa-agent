import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { Locator, Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"

const TRANSCRIPT = ".workspace-transcript"
const MESSAGE = ".workspace-message[data-role]"
const UNREAD_TURN = "[data-unread-turn]"
const CONVERSATION_TITLE = ".workspace-heading h2"

const TOTAL_TURNS = 36
const MAX_DRAWN_MESSAGES = TOTAL_TURNS

async function isAtEnd(transcript: Locator): Promise<boolean> {
  if ((await transcript.count()) === 0) return false
  return transcript.evaluate(
    (element) => element.scrollHeight - element.scrollTop - element.clientHeight < 2,
  )
}

async function readUserLines(transcript: Locator): Promise<string[]> {
  if ((await transcript.count()) === 0) return []
  return transcript
    .locator(`${MESSAGE}[data-role="user"]`)
    .evaluateAll((nodes) =>
      nodes.map((node) => ((node as HTMLElement).innerText ?? "").trim().split("\n")[0]),
    )
}

async function wheelUntil(
  page: Page,
  transcript: Locator,
  delta: number,
  done: () => Promise<boolean>,
  abort: AbortSignal,
  description: string,
): Promise<void> {
  const box = await transcript.boundingBox()
  assert.ok(box, `transcript bounding box available for ${description}`)
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
  await waitFor(
    async () => {
      if (await done()) return true
      await page.mouse.wheel(0, delta)
      return false
    },
    (reached) => reached,
    abort,
    description,
  )
}

export default story(
  {
    rule: "LONGCHAT-001",
    scenario: "long-chat-virtualized-scroll-jump-to-latest-and-end-following",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const windowHandle = await people.owner.window("chromium", { host: "desktop" })
    const { page } = windowHandle

    await page.setViewportSize({ width: 1280, height: 760 })

    const conversationId = randomUUID()
    await client.conversation.create({ conversationId, agent: agent.kind })
    const sentPrompts: string[] = []
    for (let turn = 1; turn <= TOTAL_TURNS; turn += 1) {
      const prompt = `Long chat turn ${turn} prompt line`
      sentPrompts.push(prompt)
      const body = [
        `Reply for turn ${turn}.`,
        "",
        "```ts",
        `export const turn${turn} = ${turn}`,
        "```",
        "",
        `Details line A for turn ${turn} with enough content to occupy vertical space.`,
        `Details line B for turn ${turn} for transcript virtualization and scrolling.`,
      ].join("\n")
      await agent.queueTurn({
        steps:
          turn === 3
            ? [
                {
                  do: "tool",
                  title: "Edit src/compute.ts",
                  rawInput: { path: "src/compute.ts" },
                },
                { do: "text", chunks: [body] },
                { do: "end" },
              ]
            : [{ do: "text", chunks: [body] }, { do: "end" }],
      })
      await client.conversation.submit(
        client.conversation.prepare(conversationId, prompt),
      )
      await waitFor(
        async () => {
          const view = await client.conversation.read(conversationId)
          return (
            view.messages.length >= turn * 2 &&
            view.messages.at(-1)?.status === "completed"
          )
        },
        (done) => done,
        abort,
        `long chat turn ${turn} to complete`,
      )
    }

    const row = chatRow(page, conversationId).first()
    await waitFor(
      () => row.count(),
      (count) => count > 0,
      abort,
      "long chat row to appear in sidebar/list",
    )
    await row.click()

    const transcript = page.locator(TRANSCRIPT).first()
    const newestPrompt = sentPrompts[sentPrompts.length - 1]
    await waitFor(
      async () => {
        if ((await transcript.count()) === 0) return false
        const lines = await readUserLines(transcript)
        const state = await transcript.evaluate((element, messageSel) => {
          const messages = element.querySelectorAll(messageSel)
          return {
            atEnd: element.scrollHeight - element.scrollTop - element.clientHeight < 2,
            lastRole: messages[messages.length - 1]?.getAttribute("data-role") ?? null,
          }
        }, MESSAGE)
        return (
          state.atEnd &&
          state.lastRole === "agent" &&
          (lines.length === 0 || lines[lines.length - 1] === newestPrompt)
        )
      },
      (opened) => opened,
      abort,
      "long chat to open on its newest turn",
    )

    const onOpen = await transcript.evaluate(
      (element, [unreadSel, headingSel]) => {
        const title = element.querySelector(headingSel)
        return {
          standIns: element.querySelectorAll(unreadSel).length,
          titleShown: Boolean(title && title.getClientRects().length > 0),
        }
      },
      [UNREAD_TURN, CONVERSATION_TITLE],
    )
    assert.equal(onOpen.standIns, 0, "no unread stand-ins on open")
    assert.equal(onOpen.titleShown, false, "conversation heading hidden at bottom")

    await wheelUntil(
      page,
      transcript,
      -2_000,
      async () => {
        if ((await transcript.count()) === 0) return false
        const top = await transcript.evaluate(
          (element, unreadSel) =>
            !element.querySelector(unreadSel) && element.scrollTop < 1,
          UNREAD_TURN,
        )
        if (!top) return false
        const lines = await readUserLines(transcript)
        return lines[0] === sentPrompts[0]
      },
      abort,
      "wheeling up to reach the first turn",
    )

    const shown: string[] = []
    let maxDrawn = 0
    const collectVisible = async (): Promise<boolean> => {
      const lines = await readUserLines(transcript)
      maxDrawn = Math.max(maxDrawn, await transcript.locator(MESSAGE).count())
      let overlap = Math.min(lines.length, shown.length)
      while (
        overlap > 0 &&
        lines
          .slice(0, overlap)
          .some((line, at) => line !== shown[shown.length - overlap + at])
      ) {
        overlap -= 1
      }
      shown.push(...lines.slice(overlap))
      return isAtEnd(transcript)
    }

    await wheelUntil(
      page,
      transcript,
      400,
      collectVisible,
      abort,
      "sweeping down through all turns",
    )
    await collectVisible()

    assert.ok(
      maxDrawn <= MAX_DRAWN_MESSAGES,
      `virtualized transcript held ${maxDrawn} messages, expected <= ${MAX_DRAWN_MESSAGES}`,
    )
    const missing = sentPrompts.filter((prompt) => !shown.includes(prompt))
    assert.deepEqual(missing, [], "every sent turn appeared while sweeping down")
    const ordered = shown.filter((line) => sentPrompts.includes(line))
    assert.deepEqual(ordered, sentPrompts, "turns appeared once each in order")

    await wheelUntil(
      page,
      transcript,
      -500,
      async () =>
        (await page.getByRole("button", { name: "Jump to Latest" }).count()) > 0 &&
        (await page.getByRole("button", { name: "Jump to Latest" }).first().isVisible()),
      abort,
      "Jump to Latest button to appear after scrolling up",
    )
    await page.getByRole("button", { name: "Jump to Latest" }).first().click()
    await waitFor(
      () => isAtEnd(transcript),
      (end) => end,
      abort,
      "Jump to Latest to land at the end of the transcript",
    )

    const box = await transcript.boundingBox()
    assert.ok(box)
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
    await page.mouse.wheel(0, -180)
    await waitFor(
      async () => {
        if ((await transcript.count()) === 0) return false
        return transcript.evaluate(
          (element) =>
            element.scrollHeight - element.clientHeight - element.scrollTop > 24,
        )
      },
      (moved) => moved,
      abort,
      "fresh wheel after Jump to Latest to move away from end",
    )

    await wheelUntil(
      page,
      transcript,
      -500,
      async () =>
        (await page.getByRole("button", { name: "Jump to Latest" }).count()) > 0 &&
        (await page.getByRole("button", { name: "Jump to Latest" }).first().isVisible()),
      abort,
      "Jump to Latest button to appear again before end-following checks",
    )
    await page.getByRole("button", { name: "Jump to Latest" }).first().click()
    await waitFor(
      () => isAtEnd(transcript),
      (end) => end,
      abort,
      "return to end before end-following checks",
    )

    const shortened = await transcript.evaluate(async (element) => {
      const frame = () => new Promise((resolve) => requestAnimationFrame(resolve))
      const rows = element.querySelectorAll("[data-virtual-row]")
      const last = rows[rows.length - 1] as HTMLElement | undefined
      if (!last) return null
      const height = last.getBoundingClientRect().height
      const less = Math.min(60, height / 2)
      const before = element.scrollTop
      last.style.overflow = "hidden"
      last.style.height = `${height - less}px`
      const during = element.scrollTop
      last.style.height = `${height + 200}px`
      for (let i = 0; i < 4; i += 1) await frame()
      const fromEnd = element.scrollHeight - element.scrollTop - element.clientHeight
      last.style.height = ""
      last.style.overflow = ""
      for (let i = 0; i < 4; i += 1) await frame()
      const settled = element.scrollHeight - element.scrollTop - element.clientHeight
      return { lowered: before - during, fromEnd, settled }
    })
    assert.ok(shortened, "last virtual row found for end-following check")
    assert.ok(
      shortened.lowered <= 0.5 && shortened.fromEnd <= 2 && shortened.settled <= 2,
      `transiently shortened last turn lost end-following: ${JSON.stringify(shortened)}`,
    )

    const taller = await transcript.evaluate(async (element) => {
      const frame = () => new Promise((resolve) => requestAnimationFrame(resolve))
      const rows = element.querySelectorAll("[data-virtual-row]")
      const last = rows[rows.length - 1] as HTMLElement | undefined
      if (!last) return null
      const height = last.getBoundingClientRect().height
      const outer = (element as HTMLElement).offsetHeight
      element.style.flex = "none"
      element.style.height = `${outer + 40}px`
      last.style.overflow = "hidden"
      last.style.height = `${height + 200}px`
      for (let i = 0; i < 4; i += 1) await frame()
      const fromEnd = element.scrollHeight - element.scrollTop - element.clientHeight
      element.style.flex = ""
      element.style.height = ""
      last.style.height = ""
      last.style.overflow = ""
      for (let i = 0; i < 4; i += 1) await frame()
      const settled = element.scrollHeight - element.scrollTop - element.clientHeight
      return { fromEnd, settled }
    })
    assert.ok(taller, "transcript resized for end-following check")
    assert.ok(
      taller.fromEnd <= 2 && taller.settled <= 2,
      `taller viewport lost end-following: ${JSON.stringify(taller)}`,
    )

    assert.deepEqual(windowHandle.errors(), [])
  },
)
