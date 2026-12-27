import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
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

const middleOf = (page: Page) =>
  page.locator(".phone-picture").evaluate((canvas: HTMLCanvasElement) => {
    const { width, height } = canvas
    const pen = canvas.getContext("2d")
    const [red, green, blue] = pen?.getImageData(width / 2, height / 2, 1, 1).data ?? []
    return { width, height, red, green, blue }
  })

export default story(
  {
    rule: "SIMVIEW-009",
    scenario: "person-uses-the-phone",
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
      await projectChatInWindow(page, owner, world.agent("codex"), "In the app.", abort)

      const chat = page.locator(".project-tab-body > .project-chat")
      await chat.getByRole("button", { name: "Pane Actions" }).first().click()
      await page.getByRole("menuitem", { name: "Open Simulator" }).click()
      const big = page.locator('[data-companion-view="simulator"]')
      await big.getByRole("button", { name: "Start iPhone 17" }).click()

      const screen = big.getByRole("application", { name: "Screen of iPhone 17" })
      await screen.waitFor()
      const middle = await waitFor(
        () => middleOf(page),
        ({ width }) => width === 402,
        abort,
        "the phone's picture",
      )
      assert.equal(middle.height, 874)
      assert.ok((middle.red ?? 0) > 240 && (middle.blue ?? 255) < 20, "it is orange")

      const box = await screen.boundingBox()
      assert.ok(box)
      await page.mouse.click(box.x + box.width / 2, box.y + box.height / 4)
      await page.keyboard.type("tides")
      await page.keyboard.press("Enter")
      await waitFor(
        async () => phone.did(),
        (did) => did.length >= 3,
        abort,
        "the phone to be used",
      )
      process.stdout.write(`${JSON.stringify(phone.did())}\n`)

      const opens = page.locator('[data-companion="/simulator"]').first()
      await opens.waitFor()
      assert.equal(await opens.getAttribute("aria-label"), "Open iPhone 17")
      await big.getByRole("button", { name: "Close", exact: true }).first().click()
      await big.waitFor({ state: "detached" })
      await opens.click()
      await screen.waitFor()
      await big.getByRole("button", { name: /^iPhone 17/ }).click()
      await page.getByRole("menuitem", { name: "Turn off" }).click()
      await big.getByRole("button", { name: "Start iPhone 17" }).waitFor()
      await opens.waitFor({ state: "detached" })
    } finally {
      phone.remove()
    }
  },
)
