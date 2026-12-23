import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { AGENT, appWorld, installedApp } from "../apps.ts"
import { refusal } from "../conversations.ts"

export default story(
  {
    rule: "APPRIGHT-011",
    scenario: "read-changes-nothing",
    needs: ["world.local", "agent.mock"],
    world: appWorld(),
  },
  async ({ world, people }) => {
    const owner = await people.owner.app()
    const { app: reader } = await installedApp(world, owner, "reader", ["agents.read"])
    const { app: changer } = await installedApp(world, owner, "changer", [
      "agents.change.everywhere",
    ])
    try {
      const seen = await reader.calls.agents.list()
      assert.deepEqual(
        seen.agents.map(({ agent }) => agent),
        (await owner.calls.agents.list()).agents.map(({ agent }) => agent),
      )
      const before = seen.nativeHooks[AGENT]
      const other = before !== "on"
      assert.equal(
        await refusal(
          reader.calls.agents.setNativeHooks(
            { agent: AGENT, enabled: other },
            { requestId: randomUUID() },
          ),
        ),
        "forbidden",
      )
      assert.equal((await owner.calls.agents.list()).nativeHooks[AGENT], before)

      await changer.calls.agents.setNativeHooks(
        { agent: AGENT, enabled: other },
        { requestId: randomUUID() },
      )
      assert.notEqual((await owner.calls.agents.list()).nativeHooks[AGENT], before)
      assert.equal(await refusal(changer.calls.agents.listAccounts()), "forbidden")
    } finally {
      reader.close()
      changer.close()
    }
  },
)
