import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story } from "../../src/index.ts"
import { STEP_MS, seedConversation } from "../../turns/turns.ts"
import { openPanel } from "../panel.ts"

const APART = 1.15
const STILL_MS = 400

type Point = { readonly x: number; readonly y: number }

async function lightAt(panel: Page, points: Record<string, Point>) {
  const shot = (await panel.screenshot()).toString("base64")
  return panel.evaluate(
    async ({ shot, points }) => {
      const bytes = Uint8Array.from(atob(shot), (each) => each.charCodeAt(0))
      const picture = await createImageBitmap(new Blob([bytes], { type: "image/png" }))
      const brush = new OffscreenCanvas(picture.width, picture.height).getContext("2d")
      if (!brush) throw new Error("the picture could not be read")
      brush.drawImage(picture, 0, 0)
      const scale = picture.width / innerWidth
      return Object.fromEntries(
        Object.entries(points).map(([name, { x, y }]) => {
          const { data } = brush.getImageData(x * scale, y * scale, 1, 1)
          const [red = 0, green = 0, blue = 0] = [...data].map((part) => {
            const share = part / 255
            return share <= 0.04045 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4
          })
          return [name, 0.2126 * red + 0.7152 * green + 0.0722 * blue]
        }),
      )
    },
    { shot, points },
  )
}

export default story(
  {
    rule: "PANELWORK-004",
    scenario: "message-box-stands-out",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local(), agents: { kiro: mock.kiro() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const kiro = world.agent("kiro")
    const { conversationId } = await seedConversation(
      client,
      (turn) => kiro.queueTurn(turn),
      "kiro",
      "seed panel box chat",
      abort,
    )
    const title = "Panel box chat"
    await client.sessions.rename({ sessionId: conversationId, title })
    const hostWindow = await people.owner.window("chromium", { host: "desktop" })
    const { panel, errors } = await openPanel(hostWindow.page, world.gateway, title)
    try {
      for (const dark of [true, false]) {
        await panel.evaluate((dark) => {
          document.documentElement.classList.toggle("dark", dark)
          document.documentElement.style.background = "var(--background)"
          document
            .querySelector(".nessa-panel")
            ?.setAttribute("data-surface", "translucent")
        }, dark)
        await panel.waitForTimeout(STILL_MS)
        const row = panel.locator('[data-slot="pill-composer-row"]')
        await row.waitFor({ timeout: STEP_MS })
        const box = await row.boundingBox()
        const around = await panel.locator(".nessa-composer").boundingBox()
        const answer = await panel
          .locator('[data-slot="chat-bubble"][data-tone="received"]')
          .last()
          .boundingBox()
        assert.ok(box && around && answer, "the message box and an answer are drawn")
        const middle = box.y + box.height / 2
        const light = await lightAt(panel, {
          box: { x: box.x + 6, y: middle },
          panel: { x: around.x + 6, y: middle },
          answer: { x: answer.x + 6, y: answer.y + answer.height / 2 },
        })
        const contrast = (other: "panel" | "answer") => {
          const [low = 0, high = 0] = [light["box"] ?? 0, light[other] ?? 0].sort(
            (left, right) => left - right,
          )
          return (high + 0.05) / (low + 0.05)
        }
        const theme = dark ? "dark" : "light"
        assert.ok(
          contrast("panel") >= APART,
          `${contrast("panel")} from the ${theme} panel`,
        )
        assert.ok(
          contrast("answer") > 1.02,
          `${contrast("answer")} from a ${theme} answer`,
        )
      }
      assert.deepEqual(errors, [])
    } finally {
      await panel.close()
      await hostWindow.close()
    }
  },
)
