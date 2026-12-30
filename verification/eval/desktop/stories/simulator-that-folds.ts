import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { projectChatInWindow } from "../linked-pages.ts"
import { standInPhone } from "../simulators.ts"

const filled = async (page: Page, width: number, height: number, color: string) => {
  const made = await page.evaluate(
    ([wide, high, paint]) => {
      const canvas = document.createElement("canvas")
      canvas.width = wide
      canvas.height = high
      const pen = canvas.getContext("2d")
      if (!pen) throw new Error("nothing to draw with")
      pen.fillStyle = paint
      pen.fillRect(0, 0, wide, high)
      return canvas.toDataURL("image/jpeg", 1).split(",")[1] ?? ""
    },
    [width, height, color] as const,
  )
  return Buffer.from(made, "base64")
}

const facesOf = (page: Page) =>
  page.locator(".fold-face canvas").evaluateAll((all) =>
    all.map((each) => {
      const { width, height } = each as HTMLCanvasElement
      return `${width}x${height}`
    }),
  )

export default story(
  {
    rule: "SIMVIEW-017",
    scenario: "person-folds-the-phone",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const phone = standInPhone("iPhone Duo")
    try {
      await world.server.restart({ env: phone.env })
      const owner = await people.owner.app()
      const { page } = await people.owner.window("chromium", { host: "desktop" })
      await page.setViewportSize({ width: 1280, height: 860 })
      phone.shows(await filled(page, 1398, 2034, "#ff8800"))
      phone.showsInside(await filled(page, 2007, 2853, "#0088ff"))
      await projectChatInWindow(page, owner, world.agent("codex"), "In the app.", abort)

      const chat = page.locator(".project-tab-body > .project-chat")
      await chat.getByRole("button", { name: "Pane actions" }).first().click()
      await page.getByRole("menuitem", { name: "Open simulator" }).click()
      const big = page.locator('[data-companion-view="simulator"]')
      await big.getByRole("button", { name: "Start iPhone Duo" }).click()
      const screen = big.getByRole("application", { name: "Screen of iPhone Duo" })
      await screen.waitFor()
      await waitFor(
        () => facesOf(page),
        (faces) => faces.includes("1398x2034"),
        abort,
        "the outer screen",
      )

      const tapAt = async (selector: string) => {
        const box = await big.locator(selector).boundingBox()
        assert.ok(box)
        await page.mouse.click(box.x + box.width / 2, box.y + box.height / 4)
      }
      const begun = () => phone.did().filter(({ type }) => type === "begin")
      await tapAt('[data-part="outside"] .fold-screen')
      await waitFor(
        async () => begun(),
        (all) => all.length === 1,
        abort,
        "a tap outside",
      )
      const outside = begun()[0]
      assert.ok(Math.abs(Number(outside?.x) - 0.5) < 0.01, "in the middle outside")
      assert.ok(Math.abs(Number(outside?.y) - 0.25) < 0.01, "a quarter down outside")

      await big.getByRole("button", { name: "Open", exact: true }).click()
      await waitFor(
        () => facesOf(page),
        (faces) => faces.filter((face) => face === "1427x2007").length === 2,
        abort,
        "both halves of the inner screen",
      )
      await waitFor(
        async () => phone.did(),
        (did) => did.findLast(({ folded }) => folded !== undefined)?.folded === 180,
        abort,
        "the phone to be flat",
      )
      const slider = big.getByRole("slider", { name: "How far it is open" })
      assert.equal(await slider.inputValue(), "180")
      await tapAt('[data-part="right"] .fold-screen')
      await waitFor(
        async () => begun(),
        (all) => all.length === 2,
        abort,
        "a tap inside",
      )
      const inside = begun()[1]
      assert.ok(Math.abs(Number(inside?.x) - 0.25) < 0.01, "a quarter down inside")
      assert.ok(Math.abs(Number(inside?.y) - 0.25) < 0.01, "on the right half")

      await big.getByRole("button", { name: "Rotate" }).click()
      await waitFor(
        async () => phone.did(),
        (did) => did.some(({ turned }) => turned === "landscape_left"),
        abort,
        "the phone to turn",
      )
      await big.getByRole("button", { name: "Add a screenshot to the message" }).click()
      await big.getByText("Added to your message").waitFor()
      await page.getByRole("button", { name: "Remove iPhone Duo.png" }).first().waitFor()
    } finally {
      phone.remove()
    }
  },
)
