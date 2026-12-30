import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { runTurn } from "../artifacts.ts"
import { projectChatInWindow } from "../linked-pages.ts"
import { standInPhone } from "../simulators.ts"

const orange = (page: Page) =>
  page.evaluate(() => {
    const canvas = document.createElement("canvas")
    canvas.width = 402
    canvas.height = 874
    const pen = canvas.getContext("2d")
    if (!pen) throw new Error("nothing to draw with")
    pen.fillStyle = "#ff8800"
    pen.fillRect(0, 0, canvas.width, canvas.height)
    return canvas.toDataURL("image/jpeg", 1).split(",")[1] ?? ""
  })

type Frame = {
  readonly method?: string
  readonly params?: { readonly prompt?: readonly { readonly text?: string }[] }
}

export default story(
  {
    rule: "SIMVIEW-021",
    scenario: "person-watches-in-the-chat",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const phone = standInPhone()
    try {
      await world.server.restart({ env: phone.env })
      const owner = await people.owner.app()
      const { page } = await people.owner.window("chromium", { host: "desktop" })
      await page.setViewportSize({ width: 1280, height: 860 })
      phone.shows(Buffer.from(await orange(page), "base64"))
      const codex = world.agent("codex")
      await projectChatInWindow(page, owner, codex, "In the app.", abort)
      const sessionId = (await owner.sessions.list()).items[0]?.sessionId
      assert.ok(sessionId)

      const chat = page.locator(".project-tab-body > .project-chat")
      const corner = chat.locator(".corner-view")
      const big = page.locator('[data-companion-view="simulator"]')
      const closeBig = async () => {
        await big.getByRole("button", { name: "Close", exact: true }).first().click()
        await big.waitFor({ state: "detached" })
      }
      await chat.getByRole("button", { name: "Pane actions" }).first().click()
      await page.getByRole("menuitem", { name: "Open simulator" }).click()
      await big.getByRole("button", { name: "Start iPhone 17" }).click()
      await big.locator('[data-picture="shown"]').waitFor()
      assert.equal(await corner.count(), 0, "not beside the big view")
      await closeBig()
      await corner.locator('[data-picture="shown"]').waitFor()

      const composer = await chat.locator(".desktop-composer").boundingBox()
      const small = await corner.locator(".phone-body").boundingBox()
      assert.ok(composer && small)
      assert.ok(small.y + small.height <= composer.y, "it stands above the message box")
      assert.ok(small.width < 160 && small.height > 2 * small.width, "a small phone")
      const seen = () =>
        corner
          .locator(".corner-view-bar")
          .evaluate((bar) => getComputedStyle(bar).opacity)
      assert.equal(await seen(), "0")
      await page.mouse.move(small.x + small.width / 2, small.y + small.height / 2)
      await waitFor(seen, (opacity) => opacity === "1", abort, "the frame to show")

      const from = (await codex.frames()).length
      await runTurn(
        owner,
        codex,
        sessionId,
        "What is beside us?",
        [{ do: "text", chunks: ["A phone."] }],
        "Done.",
        abort,
      )
      const told = (await codex.frames())
        .slice(from)
        .map(({ frame }) => frame as Frame)
        .flatMap(({ params }) => params?.prompt ?? [])
        .map(({ text }) => text ?? "")
        .join("\n")
      const nessa = /`([^`]+) tool`/.exec(told)?.[1]
      assert.ok(nessa, "the agent is told the command")
      const script = `${nessa} tool tap '{"x":5000,"y":2500}'`
      const taps = [{ do: "run", title: "Shell", script, save: "ran" }]
      await runTurn(owner, codex, sessionId, "Tap it", taps, "Done.", abort)
      const arrow = corner.locator("[data-agent-arrow]")
      await waitFor(
        async () => (await arrow.count()) && (await arrow.getAttribute("style")),
        (style) => String(style).includes("translate(50%, 25%)"),
        abort,
        "the agent's arrow to show in the chat",
      )

      const before = phone.did().length
      await page.mouse.click(small.x + small.width / 2, small.y + small.height / 2)
      await big.locator('[data-picture="shown"]').waitFor()
      assert.equal(phone.did().length, before, "the press opened it and touched nothing")
      await closeBig()

      await corner.locator('[data-picture="shown"]').waitFor()
      await corner.hover()
      await corner.getByRole("button", { name: "Hide" }).click()
      await corner.waitFor({ state: "detached" })
      const icon = chat.locator('[data-companion="/simulator"]').first()
      await icon.click()
      await big.locator('[data-picture="shown"]').waitFor()
      await closeBig()
      await corner.locator('[data-picture="shown"]').waitFor()
    } finally {
      phone.remove()
    }
  },
)
