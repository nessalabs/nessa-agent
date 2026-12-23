import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { appWorld, changedStarter, connectApp } from "../apps.ts"
import { refusal } from "../conversations.ts"

const DAY_MS = 86_400_000
const ASKS = ["chats.read", "usage.read.everywhere"]

export default story(
  {
    rule: "APPRIGHT-004",
    scenario: "unnamed-stays-off",
    needs: ["world.local", "agent.mock"],
    world: appWorld(),
  },
  async ({ world, people }) => {
    const owner = await people.owner.app()
    const day = (at: number) => new Date(at).toISOString().slice(0, 10)
    const now = world.clock.wallNow()
    const window = {
      from: day(now),
      to: day(now + DAY_MS),
      by: "organization" as const,
    }
    const connected = async (appId: string, choice?: { readonly turnedOff: [] }) => {
      const { package: pkg, review } = await changedStarter(
        owner,
        appId,
        "1.0.0",
        (manifest) => ({ ...manifest, requestedCapabilities: ASKS }),
      )
      await owner.apps.install(pkg, review.digest, randomUUID(), choice)
      const issued = await owner.apps.issueCredential(appId, randomUUID())
      return connectApp(world, issued.credential)
    }

    const unnamed = await connected("unnamed")
    try {
      assert.deepEqual((await owner.apps.permissions("unnamed")).turnedOff, [
        "usage.read.everywhere",
      ])
      assert.equal(await refusal(unnamed.usage.summary(window)), "forbidden")
      await unnamed.conversation.list()
    } finally {
      unnamed.close()
    }

    const chosen = await connected("chosen", { turnedOff: [] })
    try {
      assert.deepEqual((await owner.apps.permissions("chosen")).turnedOff, [])
      await chosen.usage.summary(window)
    } finally {
      chosen.close()
    }
  },
)
