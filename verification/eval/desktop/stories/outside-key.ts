import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, nessaClient, story, waitFor } from "../../src/index.ts"
import { connectPerson } from "../../src/person.ts"
import { openSettingsTab } from "../../src/window-settings.ts"

export default story(
  {
    rule: "OUTKEY-001",
    scenario: "key-made-used-revoked",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served, "the world runs a gateway")
    await nessaClient()
    const { Dashboard } =
      await import("../../../../packages/nessa-client/examples/outside-dashboard/dashboard.ts")
    const window = await people.owner.window("chromium")
    const page = window.page
    const name = `outside ${randomUUID().slice(0, 8)}`
    await openSettingsTab(page, abort, "Workspace", "Apps")
    await page.locator("[data-outside-key-open]").click()
    await page.locator("[data-outside-key-name]").fill(`${name} ${"🦊".repeat(60)}`)
    await page.locator("[data-outside-key-make]").click()
    const shown = page.locator("[data-outside-key-secret]")
    const secret = (
      await waitFor(
        async () => ((await shown.count()) > 0 ? await shown.innerText() : ""),
        (text) => text.trim() !== "",
        abort,
        "the new key's secret to show",
      )
    ).trim()
    assert.notEqual(secret, "", "making a key shows its secret")
    await page.locator("[data-outside-key-done]").click()
    assert.equal(await shown.count(), 0, "the secret is gone after Done")
    const row = page.locator("[data-outside-key]", { hasText: name })
    await waitFor(
      () => row.count(),
      (count) => count === 1,
      abort,
      "the key's row",
    )

    let opened = 0
    const dashboard = new Dashboard(
      (key: string) => {
        opened += 1
        return connectPerson(served, `outside-${randomUUID()}`, key)
      },
      () => 3,
    )
    try {
      await dashboard.connect(secret)
      const linked = await dashboard.summary()
      assert.equal(
        linked.link,
        "connected",
        `the dashboard says ${JSON.stringify(linked)}`,
      )
      assert.equal(linked.nessa?.healthy, true, "the dashboard sees Nessa healthy")
      assert.equal(linked.nessa?.chats, undefined, "a health-only key lists no chats")

      await row.locator("[data-outside-key-revoke]").click()
      await waitFor(
        () => row.count(),
        (count) => count === 0,
        abort,
        "the key's row to go",
      )
      await waitFor(
        async () => (await dashboard.summary()).link,
        (link) => link === "stopped",
        abort,
        "the dashboard to stop after Revoke",
      )
      await dashboard.connect(secret)
      assert.equal(opened, 1, "the dashboard does not link again with a revoked key")
    } finally {
      dashboard.disconnect()
    }
    assert.deepEqual(window.errors(), [])
  },
)
