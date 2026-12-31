import assert from "node:assert/strict"
import { freePort } from "../../src/gateway-env.ts"
import { advancedMode, gateway, mock, story, waitFor } from "../../src/index.ts"
import { runTurn } from "../artifacts.ts"
import { projectChatInWindow } from "../linked-pages.ts"

const answers = (port: number) =>
  fetch(`http://127.0.0.1:${port}/`).then(
    async (answer) => await answer.text(),
    () => undefined,
  )

export default story(
  {
    rule: "SERVICES-011",
    scenario: "seen-opened-stopped",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const codex = world.agent("codex")
    const { page, errors } = await people.owner.window("chromium", { host: "desktop" })
    await page.setViewportSize({ width: 1280, height: 860 })
    await advancedMode(page, abort)
    await projectChatInWindow(page, owner, codex, "In the app.", abort)
    const { items } = await owner.sessions.list({})
    assert.equal(items.length, 1, "the one chat")
    const sessionId = items[0]!.sessionId

    const port = await freePort()
    const server = `require("http").createServer((_, to) => { console.log("asked"); to.end("the shop") }).listen(${port}, "127.0.0.1", () => console.log("ready"))`
    const start = {
      do: "tool",
      title: "Start the shop",
      call: {
        server: "nessa-services",
        tool: "start",
        arguments: {
          name: "Shop",
          command: `'${process.execPath}' -e '${server}'`,
          port,
        },
      },
      save: "service",
    }
    await runTurn(owner, codex, sessionId, "Run it.", [start], "It runs.", abort)

    const beside = page.locator("[data-companion], [data-companions]")
    await page.locator("[data-companions]").first().click()
    await page.locator('[role=menu] [data-companion="/requests"]').waitFor()
    await page.locator('[role=menu] [data-companion="/services"]').click()
    const big = page.locator('[data-companion-view="services"]')
    const shop = big.locator('[data-service="Shop"]')
    const link = shop.getByRole("link", { name: `Open Shop at localhost:${port}` })
    await link.waitFor()
    assert.equal(await answers(port), "the shop")

    await shop.locator(".service-open").click()
    await shop.locator("pre", { hasText: "asked" }).waitFor()

    await world.server.restart()
    assert.equal(await answers(port), "the shop", "it outlives the gateway")
    await link.waitFor()

    await link.click()
    await page.locator(`[data-live-page="http://localhost:${port}/"]`).waitFor()
    await page.keyboard.press("Escape")

    await big.getByText("This may be out of date").waitFor({ state: "detached" })
    const stop = shop.getByRole("button", { name: "Stop Shop" })
    await waitFor(
      async () => {
        if (await stop.isEnabled({ timeout: 500 }).catch(() => false)) await stop.click()
        return await shop.getAttribute("data-state")
      },
      (state) => state === "stopped",
      abort,
      "Stop to be answered once the window is back",
    )
    await shop.getByText("Stopped", { exact: true }).waitFor()
    await waitFor(
      () => answers(port),
      (answer) => answer === undefined,
      abort,
      "the port to be free",
    )

    await shop.getByRole("button", { name: "Remove Shop" }).click()
    await big.getByText("No services", { exact: true }).waitFor()
    await beside.first().waitFor({ state: "detached" })
    const whileAway = (error: string) => /ERR_CONNECTION_(REFUSED|RESET)/.test(error)
    assert.deepEqual(
      errors().filter((error) => !whileAway(error)),
      [],
    )
  },
)
