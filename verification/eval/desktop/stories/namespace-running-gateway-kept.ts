import assert from "node:assert/strict"
import { freePort } from "../../src/gateway-env.ts"
import { gateway, story } from "../../src/index.ts"
import { assertNamesGateway, listenRecord, socketDirectory } from "../namespace.ts"

const SOCKETS = socketDirectory("kept")

export default story(
  {
    rule: "GWSTART-001",
    scenario: "running-gateway-kept",
    needs: ["world.local"],
    world: { gateway: gateway.local({ environment: { NESSA_SOCKET_DIR: SOCKETS } }) },
  },
  async ({ world, people }) => {
    const before = listenRecord(world.server.directory)
    await assertNamesGateway(before, world.gateway?.url, SOCKETS)
    const owner = await people.owner.client()
    await world.server.run(["server"], {
      env: { NESSA_PORT: String(await freePort()) },
      timeoutMs: 30_000,
    })
    assert.deepEqual(
      listenRecord(world.server.directory),
      before,
      "listen.json still names the running gateway",
    )
    await assertNamesGateway(before, world.gateway?.url, SOCKETS)
    await owner.calls.organization.listGroups()
  },
)
