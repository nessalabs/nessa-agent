import assert from "node:assert/strict"
import type { Page, Route, WebSocketRoute } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, openChat } from "../../turns/pages/chat.ts"
import { seedConversation } from "../../turns/turns.ts"

const STEP_MS = 15_000
const PROMPT = "message refused for a missing agent"

async function refuseSendOnce(page: Page): Promise<() => number> {
  let refused = 0
  await page.context().routeWebSocket(/.*/, (socket: WebSocketRoute) => {
    const server = socket.connectToServer()
    socket.onMessage((message) => {
      const frame = typeof message === "string" ? parse(message) : undefined
      if (refused === 0 && isRequest(frame) && sends(frame, PROMPT)) {
        refused += 1
        socket.send(
          JSON.stringify({
            type: "res",
            id: frame.id,
            ok: false,
            error: { code: "agent_not_configured", message: "claude is not installed" },
          }),
        )
        return
      }
      server.send(message)
    })
    server.onMessage((message) => socket.send(message))
  })
  return () => refused
}

function parse(text: string): unknown {
  try {
    return JSON.parse(text)
  } catch {
    return undefined
  }
}

function isRequest(frame: unknown): frame is { id: string; method: string } {
  return (
    typeof frame === "object" &&
    frame !== null &&
    typeof (frame as { id?: unknown }).id === "string" &&
    typeof (frame as { method?: unknown }).method === "string"
  )
}

function sends(frame: { method: string }, text: string): boolean {
  return frame.method === "conversation.send" && JSON.stringify(frame).includes(text)
}

async function claudeMissing(page: Page): Promise<() => number> {
  let reads = 0
  await page.route("**/onboarding/agents", (route: Route) => {
    reads += 1
    return route.fulfill({
      status: 200,
      contentType: "application/json",
      body: JSON.stringify({ agents: [{ id: "claude", readiness: "not-installed" }] }),
    })
  })
  return () => reads
}

export default story(
  {
    rule: "AGENTMISS-001",
    scenario: "short-card-in-chat",
    needs: [
      "world.local",
      "agent.mock",
      "agent.mock.claude",
      "world.window.chromium",
      "world.window.host",
    ],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const { conversationId } = await seedConversation(
      client,
      (turn) => world.agent("claude").queueTurn(turn),
      "claude",
      "seed missing agent chat",
      abort,
    )
    const window = await people.owner.window("chromium", { host: "desktop" })
    try {
      const { page } = window
      const reads = await claudeMissing(page)
      const refusals = await refuseSendOnce(page)
      await page.reload()
      await page.setViewportSize({ width: 1000, height: 760 })
      const dock = await openChat(page, conversationId)
      const field = dock.getByRole("textbox", { name: "Message" })
      await field.fill(PROMPT)
      await dock.getByRole("button", { name: "Send" }).click({ timeout: STEP_MS })

      const pane = page.locator(chat.focusedPane)
      const card = pane.locator('section[aria-label="Claude setup"] .agent-mark-card')
      const title = card.locator("h3")
      await waitFor(
        async () =>
          (await card.count()) > 0
            ? ((await title.textContent({ timeout: 1_000 }).catch(() => "")) ?? "")
            : "",
        (text) => text === "Claude isn’t installed",
        abort,
        "the short missing-agent card to say Claude isn’t installed",
      )
      assert.equal(refusals(), 1, "the window's send was refused once")
      assert.equal(await card.locator(".agent-mark-card-mark svg").count(), 1)
      assert.equal(await card.locator(".agent-mark-card-text p").count(), 0)
      assert.deepEqual(
        (await card.locator("button").allTextContents()).map((each) => each.trim()),
        ["Retry", "Close"],
      )
      const box = await card.boundingBox()
      const paneBox = await pane.boundingBox()
      assert.ok(box && paneBox, "the card and its pane have boxes")
      assert.ok(box.height <= 90, `card height ${box.height} is one short row`)
      assert.ok(
        box.x >= paneBox.x - 1 && box.x + box.width <= paneBox.x + paneBox.width + 1,
        "the card stays inside its pane",
      )

      const before = reads()
      await card.getByRole("button", { name: "Retry" }).click({ timeout: STEP_MS })
      await waitFor(
        async () => ({
          reads: reads(),
          title: (await title.textContent({ timeout: 1_000 }).catch(() => "")) ?? "",
          held: await card
            .getByRole("button", { name: "Retry" })
            .isDisabled()
            .catch(() => true),
        }),
        (seen) =>
          seen.reads > before && seen.title === "Claude isn’t installed" && !seen.held,
        abort,
        "Retry to read readiness again and keep the short card",
      )

      await card.getByRole("button", { name: "Close" }).click({ timeout: STEP_MS })
      await waitFor(
        () => card.count(),
        (count) => count === 0,
        abort,
        "Close to take the card away",
      )
      assert.deepEqual(
        window.errors().filter((error) => !error.includes("agent_not_configured")),
        [],
      )
    } finally {
      await window.close()
    }
  },
)
