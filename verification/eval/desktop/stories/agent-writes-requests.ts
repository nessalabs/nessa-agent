import assert from "node:assert/strict"
import { freePort } from "../../src/gateway-env.ts"
import { advancedMode, gateway, mock, story } from "../../src/index.ts"
import { runTurn } from "../artifacts.ts"
import { projectChatInWindow } from "../linked-pages.ts"

const serverOf = (port: number) => `
const orders = []
require("node:http").createServer(async (from, to) => {
  let body = ""
  for await (const part of from) body += part
  if (from.method === "POST") orders.push(JSON.parse(body))
  to.writeHead(from.method === "POST" ? 201 : 200, { "content-type": "application/json" })
  to.end(JSON.stringify({ by: from.headers["x-by"], orders }))
}).listen(${port}, "127.0.0.1")
`

const requestsTo = (port: number) =>
  [
    `@shop = http://localhost:${port}`,
    "# @name All orders",
    "GET {{shop}}/orders",
    "###",
    "# @name Place an order",
    "POST {{shop}}/orders",
    "Content-Type: application/json",
    "X-By: the file",
    "",
    '{ "mug": 1 }',
    "",
  ].join("\n")

export default story(
  {
    rule: "APITEST-010",
    scenario: "written-sent-changed",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const codex = world.agent("codex")
    const { page, errors } = await people.owner.window("chromium")
    await page.setViewportSize({ width: 1280, height: 860 })
    await advancedMode(page, abort)
    await projectChatInWindow(page, owner, codex, "In the app.", abort)
    const { items } = await owner.sessions.list({})
    assert.equal(items.length, 1, "the one chat")
    const sessionId = items[0]!.sessionId

    const port = await freePort()
    const steps = [
      { do: "write", path: "shop.cjs", text: serverOf(port) },
      { do: "write", path: "api/shop.http", text: requestsTo(port) },
      {
        do: "tool",
        title: "Start the shop",
        call: {
          server: "nessa-services",
          tool: "start",
          arguments: { name: "Shop", command: `'${process.execPath}' shop.cjs`, port },
        },
        save: "service",
      },
    ]
    await runTurn(owner, codex, sessionId, "Make it.", steps, "It runs.", abort)

    await page.locator("[data-companions]").first().click()
    await page.locator('[role=menu] [data-companion="/requests"]').click()
    const big = page.locator('[data-companion-view="requests"]')
    const list = big.getByRole("navigation", { name: "Requests" })
    const form = big.getByRole("form", { name: "Request" })
    const send = form.getByRole("button", { name: "Send", exact: true })
    const answer = big.getByRole("region", { name: "Answer" })

    await list.getByRole("button", { name: /All orders/ }).click()
    await form.getByText(`localhost:${port}/orders`).waitFor()
    await send.click()
    await answer.getByText("200 OK").waitFor()
    await answer.getByText('"orders": []').waitFor()

    await list.getByRole("button", { name: /Place an order/ }).click()
    await form.getByText("POST").first().waitFor()
    const body = form.getByRole("textbox", { name: "Body" })
    assert.equal(await body.inputValue(), '{ "mug": 1 }')
    await send.click()
    await answer.getByText("201 Created").waitFor()
    await answer.getByText('"the file"').waitFor()
    await body.fill('{ "tote": 7 }')
    await big.getByText("The request has changed since this answer.").waitFor()
    await page.keyboard.press("ControlOrMeta+Enter")
    await answer.getByText('"tote"').waitFor()

    const got = (await (await fetch(`http://127.0.0.1:${port}/orders`)).json()) as {
      orders: unknown
    }
    assert.deepEqual(got.orders, [{ mug: 1 }, { tote: 7 }], "each was sent once")
    assert.deepEqual(errors(), [])
  },
)
