import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { appWorld, audited, connectApp, FULL, install } from "../apps.ts"

export default story(
  {
    rule: "APPCRED-001",
    scenario: "exact-capabilities",
    needs: ["world.local", "agent.mock", "records.read"],
    world: appWorld(),
  },
  async ({ world, people }) => {
    const owner = await people.owner.client()
    const review = await install(owner, "exact", FULL)
    assert.deepEqual(review.requestedCapabilities, ["sessions.read", "sessions.change"])
    const issued = await owner.plugins.issueCredential(
      { pluginId: "exact" },
      { requestId: randomUUID() },
    )
    assert.deepEqual(issued.capabilities, ["sessions.read", "sessions.change"])
    assert.ok(
      await audited(world, "exact", "app_credential", "issued"),
      "the apps audit records the issue",
    )
    const app = await connectApp(world, issued.credential)
    try {
      assert.match(
        app.productSession.principalId,
        /^app:/,
        "the app signs in as a principal of its own",
      )
    } finally {
      app.close()
    }
  },
)
