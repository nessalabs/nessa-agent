import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"

const ENGINE = process.env.REPRO_ENGINE === "webkit" ? "webkit" : "chromium"
const SHOTS = process.env.REPRO_SHOTS ?? "/tmp"
const TRANSCRIPT = ".workspace-transcript"
const MESSAGE = ".workspace-message[data-role]"

function paragraph(index: number): string {
  return `Finding ${index}: ${"the report notes a staleness bot and decision graphs ".repeat(12)}`
}

export default story(
  {
    rule: "REPRO-001",
    scenario: "finished-long-turn-reopens",
    needs: ["world.local", ENGINE === "webkit" ? "world.window.webkit" : "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    let client = await people.owner.app()
    const agent = world.agent("codex")
    const windowHandle = await people.owner.window(ENGINE, { host: "desktop" })
    const { page } = windowHandle
    await page.setViewportSize({ width: 1280, height: 760 })

    const other = randomUUID()
    await client.conversation.create({ conversationId: other, agent: agent.kind })
    await agent.queueTurn({ steps: [{ do: "text", chunks: ["Other chat."] }, { do: "end" }] })
    await client.conversation.submit(client.conversation.prepare(other, "other"))

    const entries = (status: string) =>
      [1, 2, 3, 4, 5].map((n) => ({ content: `Step ${n}`, priority: "medium", status }))
    const tools = Array.from({ length: 30 }, (_, n) => ({
      do: "tool",
      title: `Fetch source ${n}`,
      kind: "fetch",
      output: `page ${n} `.repeat(600),
    }))
    const chunks = Array.from({ length: 30 }, (_, n) => paragraph(n) + "\n\n")
    const transcript = page.locator(TRANSCRIPT).first()
    const look = async (label: string) => {
      const state = await transcript.evaluate((element, messageSel) => {
        const messages = [...element.querySelectorAll(messageSel)]
        const b = element.getBoundingClientRect()
        return {
          scrollTop: element.scrollTop,
          scrollHeight: element.scrollHeight,
          clientHeight: element.clientHeight,
          messages: messages.length,
          visible: messages.filter((m) => {
            const r = m.getBoundingClientRect()
            return r.bottom > b.top && r.top < b.bottom && r.height > 0
          }).length,
          text: (element as HTMLElement).innerText.slice(0, 200),
        }
      }, MESSAGE)
      console.log(label, JSON.stringify(state))
      await page.screenshot({ path: `${SHOTS}/repro-${ENGINE}-${label}.png` })
      return state
    }
    const run = async (mode: "away" | "watch" | "narrow" | "restart") => {
      await page.setViewportSize({ width: mode === "narrow" ? 760 : 1280, height: 760 })
      const conversationId = randomUUID()
      await client.conversation.create({ conversationId, agent: agent.kind })
      await agent.queueTurn({
        steps: [
          { do: "plan", entries: entries("in_progress") },
          ...tools.slice(0, 15),
          { do: "text", chunks: ["Halfway."], delayMs: 1500 },
          ...tools.slice(15),
          { do: "plan", entries: entries("completed") },
          { do: "text", chunks, delayMs: 150 },
          { do: "text", chunks: ["Done."], delayMs: 6000 },
          { do: "end" },
        ],
      })
      await client.conversation.submit(
        client.conversation.prepare(conversationId, `Research ADRs ${mode}`),
      )
      const row = chatRow(page, conversationId).first()
      await waitFor(() => row.count(), (count) => count > 0, abort, "row")
      await row.click()
      if (mode === "restart") {
        await page.waitForTimeout(800)
        await world.server.restart()
        client = await people.owner.app()
      } else if (mode !== "watch") {
        await waitFor(
          async () => (await transcript.innerText().catch(() => "")).includes("Finding 29"),
          (seen) => seen,
          abort,
          "the reply to stream in",
        )
        await look("before-away")
        await chatRow(page, other).first().click()
      }
      await waitFor(
        async () => (await client.conversation.read(conversationId)).messages.at(-1)?.status,
        (status) => status === "completed" || status === "failed" || status === "cancelled",
        abort,
        "the long turn to finish",
      )
      if (mode === "narrow") await page.setViewportSize({ width: 1280, height: 760 })
      if (mode === "away" || mode === "narrow") await row.click()
      await page.waitForTimeout(3000)
      return look(mode)
    }
    const results = []
    for (const mode of ["watch", "away", "narrow", "restart"] as const) results.push(await run(mode))
    assert.ok(results.every((each) => each.visible > 0), "nothing visible")
  },
)
