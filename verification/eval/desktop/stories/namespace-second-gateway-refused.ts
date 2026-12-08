import assert from "node:assert/strict"
import { gateway, story } from "../../src/index.ts"
import {
  assertNamesGateway,
  freePort,
  listenRecord,
  removeSocketDirectory,
  socketDirectory,
} from "../namespace.ts"

const SOCKETS = socketDirectory("second-gateway-refused")

export default story(
  {
    rule: "GWSTART-001",
    scenario: "second-gateway-refused",
    needs: ["world.local"],
    world: { gateway: gateway.local({ environment: { NESSA_SOCKET_DIR: SOCKETS } }) },
  },
  async ({ world }) => {
    try {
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
    } finally {
      removeSocketDirectory(SOCKETS)
    }
  },
)
