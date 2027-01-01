import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gatewayHost } from "../../src/desktop-host.mjs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"

const TABS = '.nessa-chrome [data-slot="chat-tabs"]'
const ASKS_WHILE_GONE = 5

type Host = {
  __fakeHostUnanswered: boolean
  __fakeHostAsked: { load_gateway_endpoint: number }
}

export default story(
  {
    rule: "GWSTART-006",
    scenario: "panel-reconnects-by-itself",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served, "local gateway is running")
    const opened = await people.owner.window("chromium", { host: "desktop" })
    const panel = await opened.page.context().newPage()
    await panel.addInitScript(gatewayHost, {
      endpoint: served.url.replace(/^http/, "ws"),
      credential: readFileSync(served.appTokenFile, "utf8").trim(),
      panel: true,
    })
    await panel.goto(`${new URL(opened.page.url()).origin}/index.html`, {
      waitUntil: "domcontentloaded",
      timeout: 60_000,
    })
    await panel.locator(TABS).waitFor()
    const connected = () => panel.getByText("Connected", { exact: true }).count()
    await waitFor(connected, (count) => count > 0, abort, "the panel to connect")

    const asked = () =>
      panel.evaluate(
        () => (window as unknown as Host).__fakeHostAsked.load_gateway_endpoint,
      )
    const unanswered = (value: boolean) =>
      panel.evaluate((gone) => {
        ;(window as unknown as Host).__fakeHostUnanswered = gone
      }, value)

    await unanswered(true)
    const before = await asked()
    await world.server.restart()
    await waitFor(
      asked,
      (count) => count >= before + ASKS_WHILE_GONE,
      abort,
      "the panel to keep asking for a gateway that does not answer",
    )
    assert.equal(
      await panel.getByText("Not connected", { exact: true }).count(),
      0,
      "the panel is still reconnecting, not given up",
    )
    await unanswered(false)
    await waitFor(connected, (count) => count > 0, abort, "the panel to reconnect")
  },
)
