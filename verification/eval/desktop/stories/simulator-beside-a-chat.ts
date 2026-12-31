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
      await chat.getByRole("button", { name: "Pane actions" }).first().click()
      await page.getByRole("menuitem", { name: "Open simulator" }).click()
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
      await page.mouse.move(box.x + box.width / 2, box.y + box.height / 4)
      await page.mouse.down()
      await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2, { steps: 4 })
      await waitFor(
        async () => phone.did(),
        (did) => did.some(({ type }) => type === "move"),
        abort,
        "the phone to follow the finger before it is lifted",
      )
      await page.mouse.up()
      await page.keyboard.type("tides")
      await page.keyboard.press("Enter")
      const keys = [0x17, 0x0c, 0x07, 0x08, 0x16, 0x28]
      const did = await waitFor(
        async () => phone.did(),
        (did) => did.filter(({ input }) => input === 6).length >= 2 * keys.length,
        abort,
        "the phone to be used",
      )
      const touches = did.filter(({ input }) => input === 3)
      const kinds = touches.map(({ type }) => type)
      assert.equal(kinds[0], "begin")
      assert.equal(kinds.at(-1), "end")
      assert.ok(Math.abs(Number(touches.at(-1)?.y) - 0.5) < 0.01, "lifted half way down")
      assert.ok(Math.abs(Number(touches[0]?.x) - 0.5) < 0.01, "in the middle")
      assert.ok(Math.abs(Number(touches[0]?.y) - 0.25) < 0.01, "a quarter down")
      assert.deepEqual(
        did.filter(({ input }) => input === 6).map(({ type, usage }) => [type, usage]),
        keys.flatMap((usage) => [
          ["down", usage],
          ["up", usage],
        ]),
      )

      const before = phone.did().length
      const point = big.getByRole("button", {
        name: "Point at something for the message",
      })
      await point.click()
      await big.locator(".phone-stage").click({ position: { x: 3, y: 3 } })
      await page.keyboard.press("Escape")
      assert.equal(await point.getAttribute("aria-pressed"), "false")
      assert.ok(await screen.isVisible(), "escape leaves the phone open")
      await point.click()
      await page.mouse.move(box.x + box.width / 2, box.y + box.height * 0.275)
      const named = big.locator(".phone-trouble")
      await waitFor(
        () => named.textContent(),
        (words) => words === "“General” button",
        abort,
        "the button under the pointer to be named",
      )
      await page.mouse.down()
      await page.mouse.up()
      const quote = big.locator(".desktop-composer-quote .desktop-quote-chip")
      await quote.first().waitFor()
      assert.equal(await quote.count(), 1)
      assert.match(
        (await quote.textContent()) ?? "",
        /“General” button on the iPhone 17 simulator/,
      )
      await waitFor(
        () =>
          page.evaluate(
            () => document.activeElement?.closest("[data-composer-field]") !== null,
          ),
        (isThere) => isThere,
        abort,
        "the message box to take what is typed next",
      )
      assert.equal(phone.did().length, before, "the phone was not touched")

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
