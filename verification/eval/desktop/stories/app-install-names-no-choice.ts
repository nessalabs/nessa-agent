import assert from "node:assert/strict"
import { sentPackage } from "../../src/client-steps.ts"
import { story } from "../../src/index.ts"
import { appWorld, changedStarter, connectApp } from "../apps.ts"
import { refusal } from "../conversations.ts"

const DAY_MS = 86_400_000
const ASKS = ["sessions.read", "usage.read.everywhere"]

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
      const transfer = await sentPackage(owner, pkg)
      await owner.plugins.install({ transfer, reviewedDigest: review.digest, ...choice })
      const issued = await owner.plugins.issueCredential({ pluginId: appId })
      return connectApp(world, issued.credential)
    }

    const unnamed = await connected("unnamed")
    try {
      assert.deepEqual(
        (await owner.plugins.getPermissions({ pluginId: "unnamed" })).turnedOff,
        ["usage.read.everywhere"],
      )
      assert.equal(await refusal(unnamed.account.getUsageSummary(window)), "not_allowed")
      await unnamed.sessions.list({})
    } finally {
      unnamed.close()
    }

    const chosen = await connected("chosen", { turnedOff: [] })
    try {
      assert.deepEqual(
        (await owner.plugins.getPermissions({ pluginId: "chosen" })).turnedOff,
        [],
      )
      await chosen.account.getUsageSummary(window)
    } finally {
      chosen.close()
    }
  },
)
