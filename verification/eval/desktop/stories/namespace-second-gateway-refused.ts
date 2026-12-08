import assert from "node:assert/strict"
import { freePort } from "../../src/gateway-env.ts"
import { gateway, story } from "../../src/index.ts"
import { assertNamesGateway, listenRecord, socketDirectory } from "../namespace.ts"

const SOCKETS = socketDirectory("second-gateway-refused")

export default story(
  {
    rule: "GWSTART-001",
    scenario: "second-gateway-refused",
    needs: ["world.local"],
    world: { gateway: gateway.local({ environment: { NESSA_SOCKET_DIR: SOCKETS } }) },
  },
  async ({ world }) => {
    const before = listenRecord(world.server.directory)
    await assertNamesGateway(before, world.gateway?.url, SOCKETS)
    const second = await world.server.run(["server"], {
      env: { NESSA_PORT: String(await freePort()) },
      timeoutMs: 30_000,
    })
    assert.equal(
      second.status,
      29,
      `the second gateway exited ${second.status}: ${second.stderr.slice(-400)}`,
    )
    assert.match(second.stderr, /namespace_in_use/)
  },
)
