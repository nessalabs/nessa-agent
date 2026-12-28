import assert from "node:assert/strict"
import type { WebSocketRoute } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const UNSENT_ROW = "[data-unsent].workspace-unsent"
const MESSAGE = ".workspace-message[data-role]"

function safeParse(text: string): unknown {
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

export default story(
  {
    rule: "SENDFAIL-001",
    scenario: "send-failure-compact-recovery-retry-without-duplication-and-dismiss",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const windowHandle = await people.owner.window("chromium")
    const { page } = windowHandle

    await page.setViewportSize({ width: 1000, height: 800 })
    const chatId = await createChatInWindow(
      page,
      client,
      agent,
      "send failure seed prompt",
      "send failure seed reply",
      abort,
    )

    let refusedCount = 0
    await page
      .context()
      .routeWebSocket(
        /\/(?:browser\/session|connection)(?:\?|$)/,
        (socket: WebSocketRoute) => {
          const server = socket.connectToServer()
          socket.onMessage((message) => {
            const frame: unknown =
              typeof message === "string" ? safeParse(message) : undefined
            if (
              refusedCount < 2 &&
              isRequest(frame) &&
              frame.method === "sessions.send"
            ) {
              refusedCount += 1
              socket.send(
                JSON.stringify({
                  type: "res",
                  id: frame.id,
                  ok: false,
                  error: {
                    code: "invalid_request",
                    message: "simulated send refusal diagnostic",
                    applied: "no",
                  },
                }),
              )
              return
            }
            server.send(message)
          })
        },
      )

    await page.reload()
    const row = chatRow(page, chatId).first()
    await waitFor(
      () => row.count(),
      (count) => count > 0,
      abort,
      "chat row to appear after reload with submit interceptor",
    )
    await row.click()
    await waitFor(
      () => page.getByText("send failure seed reply").count(),
      (count) => count > 0,
      abort,
      "seeded reply to render before triggering send failure",
    )

    const field = page.getByRole("textbox", { name: "Message" }).first()
    await field.fill("message that initially fails")
    await page.getByRole("button", { name: "Send", exact: true }).first().click()

    await waitFor(
      () => page.locator(UNSENT_ROW).count(),
      (count) => count === 1,
      abort,
      "unsent recovery row to appear on refused send",
    )
    assert.equal(refusedCount, 1)

    const measured = await page.evaluate(
      ([unsentSel, msgSel]) => {
        const notice = document.querySelector(unsentSel)
        const composer = document.querySelector("[data-composer-field]")
        if (!notice || !composer) return null
        const noticeBox = notice.getBoundingClientRect()
        const composerBox = composer.getBoundingClientRect()
        const overflow = Array.from(
          document.querySelectorAll(`${unsentSel}, ${unsentSel} button`),
        ).some((el) => {
          const box = el.getBoundingClientRect()
          return box.left < 0 || box.right > innerWidth + 1
        })
        return {
          text: (notice.textContent ?? "").trim(),
          aboveComposer: noticeBox.bottom <= composerBox.top + 1,
          overflow,
          userMessages: document.querySelectorAll(`${msgSel}[data-role="user"]`).length,
        }
      },
      [UNSENT_ROW, MESSAGE],
    )
    assert.ok(measured, "unsent notice measured")
    assert.ok(
      measured.text.includes("Couldn’t send"),
      `compact unsent text expected, got ${JSON.stringify(measured.text)}`,
    )
    assert.equal(
      measured.text.includes("simulated send refusal diagnostic"),
      false,
      "raw diagnostic string must not clutter compact notice",
    )
    assert.equal(measured.aboveComposer, true, "unsent notice sits above composer")
    assert.equal(measured.overflow, false, "unsent notice does not overflow viewport")
    assert.equal(measured.userMessages, 2, "seed prompt + single unsent user message")

    await page.locator("[data-unsent-retry]").first().click()
    await waitFor(
      () => refusedCount,
      (count) => count === 2,
      abort,
      "retry click to re-attempt sessions.send",
    )
    await waitFor(
      () => page.locator(UNSENT_ROW).count(),
      (count) => count === 1,
      abort,
      "unsent recovery row to reappear after second refusal",
    )
    assert.equal(
      await page.locator(`${MESSAGE}[data-role="user"]`).count(),
      2,
      "retrying failed send must not duplicate the user message",
    )

    await page.locator("[data-unsent-dismiss]").first().click()
    await waitFor(
      () => page.locator(UNSENT_ROW).count(),
      (count) => count === 0,
      abort,
      "Dismiss to remove unsent recovery row",
    )
    assert.equal(
      await page.locator(`${MESSAGE}[data-role="user"]`).count(),
      1,
      "Dismiss removes the failed user message cleanly",
    )

    assert.deepEqual(
      windowHandle
        .errors()
        .filter((error) => !error.includes("simulated send refusal diagnostic")),
      [],
    )
  },
)
