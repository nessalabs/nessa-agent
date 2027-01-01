import assert from "node:assert/strict"
import { createServer } from "node:http"
import type { AddressInfo } from "node:net"
import { defaultModel } from "../linked-folder-chats.ts"
import { gateway, mock, story } from "../../src/index.ts"

const PAGE = Buffer.from(
  Array.from({ length: 50_000 }, (_, at) => `line ${at}\n`).join(""),
)

export default story(
  {
    rule: "LOCALPAGES-007",
    scenario: "a-long-page-whole-and-gone-after-a-restart",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ people, world }) => {
    assert.ok(world.gateway)
    const asked: string[] = []
    const shop = createServer((request, answer) => {
      asked.push(request.url ?? "")
      if (request.url === "/old") answer.writeHead(302, { location: "/long" }).end()
      else answer.end(PAGE)
    })
    await new Promise<void>((ready) => shop.listen(0, "127.0.0.1", ready))
    try {
      let phone = await people.owner.app()
      const { project } = await phone.projects.create({
        name: "Shop",
        agent: "claude",
        model: await defaultModel(phone),
        coordinator: false,
      })
      const { port } = shop.address() as AddressInfo
      const get = (path: string, at = port) =>
        phone.window.requestLocalPage({
          projectId: project.projectId,
          port: at,
          method: "GET",
          path,
          headers: [],
        })

      const moved = await get("/old")
      assert.equal(moved.status, 302)
      assert.deepEqual(asked, ["/old"], "a redirect is told, not followed")
      const own = Number(new URL(world.gateway.url).port)
      await assert.rejects(get("/", own), { code: "local_page_port_refused" })

      const first = await get("/long")
      assert.deepEqual([first.size, first.truncated], [PAGE.length, false])
      let whole = Buffer.from(first.body, "base64")
      let parts = 1
      while (whole.length < first.size) {
        const { body } = await phone.window.readLocalPage({
          answerId: first.answerId!,
          offset: whole.length,
        })
        whole = Buffer.concat([whole, Buffer.from(body, "base64")])
        parts += 1
      }
      assert.ok(parts > 1, "it takes more than one message")
      assert.ok(whole.equals(PAGE), "the parts are the page")

      const half = await get("/long")
      await world.server.restart()
      phone = await people.owner.app()
      const offset = Buffer.from(half.body, "base64").length
      await assert.rejects(
        phone.window.readLocalPage({ answerId: half.answerId!, offset }),
        { code: "local_page_answer_gone" },
      )
      assert.equal((await get("/long")).status, 200, "and it can be asked for again")
    } finally {
      shop.close()
    }
  },
)
