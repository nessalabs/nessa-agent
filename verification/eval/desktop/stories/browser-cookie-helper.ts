import assert from "node:assert/strict"
import { gateway, mock, openSettings, story, waitFor } from "../../src/index.ts"

export default story(
  {
    rule: "BCOOKIE-005",
    scenario: "settings-helper-status",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const window = await people.owner.window("chromium", { host: "desktop" })
    const { page } = window
    await page.evaluate(() => {
      const target = globalThis as unknown as {
        __fakeBrowserProfile: (query: { kind: string }) => Promise<unknown>
      }
      target.__fakeBrowserProfile = (query) =>
        Promise.resolve(
          query.kind === "helpers"
            ? {
                kind: "helpers",
                helpers: [
                  { hosts: ["sso.example.com"], state: "ready" },
                  { hosts: ["login.example.org", "id.example.org"], state: "missing" },
                  { hosts: ["auth.example.net"], state: "failed" },
                ],
              }
            : { kind: "kept" },
        )
    })
    await openSettings(page, abort, "Browser")
    const panel = page.locator("#settings-panel")
    await waitFor(
      () => panel.locator("[data-cookie-helper]").count(),
      (count) => count === 3,
      abort,
      "three cookie helper rows",
    )
    const rows = await panel
      .locator("[data-cookie-helper]")
      .evaluateAll((nodes) =>
        nodes.map((node): [string, string] => [
          node.getAttribute("data-cookie-helper") ?? "",
          node.textContent ?? "",
        ]),
      )
    assert.equal(rows[0][0], "ready")
    assert.match(rows[0][1], /sso\.example\.com/)
    assert.match(rows[0][1], /Ready/)
    assert.equal(rows[1][0], "missing")
    assert.match(rows[1][1], /login\.example\.org, id\.example\.org/)
    assert.match(rows[1][1], /Helper not found/)
    assert.equal(rows[2][0], "failed")
    assert.match(rows[2][1], /Last run failed/)
    const text = await panel.innerText()
    assert.match(text, /Sign out of all/)
  },
)
