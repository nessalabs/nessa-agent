import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import {
  advancedMode,
  closeSettings,
  gateway,
  mock,
  story,
  waitFor,
  type PersonClient,
} from "../../src/index.ts"
import { chat } from "../pages/chat.ts"
import { STEP_MS } from "../turns.ts"

async function readLaunchState(client: PersonClient, agent: string) {
  const now = await client.agents.list()
  return {
    stored: now.launchSources.find((each) => each.agent === agent)?.source,
    started: now.agents.find((each) => each.agent === agent)?.launchSource,
  }
}

export default story(
  {
    rule: "AGENTSEL-008",
    scenario: "mock-agents-apply-after-restart",
    needs: ["world.local", "agent.mock", "world.window.chromium"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const client = await people.owner.app()
    const first = (await client.agents.list()).agents[0]
    assert.ok(first, "agents.list must configure at least one agent")
    const agent = first.agent
    assert.equal(first.launchSource, "default")

    const openMockAgentsTab = async (
      page: Awaited<ReturnType<typeof people.owner.window>>["page"],
    ) => {
      if ((await page.locator(".settings").count()) === 0) {
        await page.keyboard.press("ControlOrMeta+,")
      }
      await page.locator(".settings-nav-item", { hasText: "Advanced" }).click({
        timeout: STEP_MS,
      })
      await page
        .locator('.settings-tabs [role="tab"]', { hasText: "Mock agents" })
        .click({
          timeout: STEP_MS,
        })
    }

    const waitForGateway = async (
      holds: (started: string | undefined) => boolean,
      what: string,
    ) => {
      const fresh = await waitFor(
        async () => {
          const probe = await people.owner.connect().catch(() => null)
          if (probe === null) return undefined
          const listed = await probe.agents.list().catch(() => null)
          probe.close()
          if (listed === null) return undefined
          const started = listed.agents.find((each) => each.agent === agent)?.launchSource
          return holds(started) ? { listed, started } : undefined
        },
        (found) => found !== undefined,
        abort,
        what,
      )
      assert.ok(fresh)
      return fresh
    }

    let afterMockStarted: string | undefined
    const firstWindow = await people.owner.window("chromium")
    try {
      await openMockAgentsTab(firstWindow.page)
      const row = firstWindow.page.locator(`[data-setting="${agent}-launch-source"]`)
      const toggle = row.locator('[role="switch"]')
      const restartButton = firstWindow.page.locator(
        '[data-action="apply-launch-sources"]',
      )
      await toggle.waitFor({ state: "visible", timeout: STEP_MS })
      assert.equal(await toggle.getAttribute("aria-checked"), "false")

      await toggle.click({ timeout: STEP_MS })
      await waitFor(
        async () => (await readLaunchState(client, agent)).stored,
        (stored) => stored === "mock",
        abort,
        `stored launch source for ${agent} to become mock`,
      )
      await waitFor(
        async () =>
          (await row.count()) > 0
            ? ((await row.textContent({ timeout: 1_000 }).catch(() => "")) ?? "")
            : "",
        (text) => text.includes("Mock after restart"),
        abort,
        "row to report Mock after restart",
      )
      assert.equal((await readLaunchState(client, agent)).started, "default")
      assert.deepEqual(firstWindow.errors(), [])
      await restartButton.click({ timeout: STEP_MS })
      afterMockStarted = (
        await waitForGateway(
          (started) => started === "mock" || started === "mockMissing",
          `gateway to restart with ${agent} launchSource mock or mockMissing`,
        )
      ).started
    } finally {
      await firstWindow.close()
    }

    const mockWindow = await people.owner.window("chromium")
    try {
      await openMockAgentsTab(mockWindow.page)
      const row = mockWindow.page.locator(`[data-setting="${agent}-launch-source"]`)
      const expectedText =
        afterMockStarted === "mock" ? "Running the mock" : "Mock not found"
      await waitFor(
        async () =>
          (await row.count()) > 0
            ? ((await row.textContent({ timeout: 1_000 }).catch(() => "")) ?? "")
            : "",
        (text) => text.includes(expectedText),
        abort,
        `row to report ${expectedText}`,
      )
      assert.deepEqual(mockWindow.errors(), [])
    } finally {
      await mockWindow.close()
    }

    const reconnected = await people.owner.connect()
    try {
      const attempt = randomUUID()
      const once = await reconnected.agents.setLaunchSource(agent, "default", attempt)
      const again = await reconnected.agents.setLaunchSource(agent, "default", attempt)
      assert.equal(once.applied, true)
      assert.equal(again.applied, false)

      const revertCommand = randomUUID()
      const revertStart = await reconnected.agents.applyLaunchSources(revertCommand)
      const revertRetry = await reconnected.agents.applyLaunchSources(revertCommand)
      assert.equal(revertStart.restarting, true)
      assert.equal(revertRetry.restarting, true)
    } finally {
      reconnected.close()
    }

    await waitForGateway(
      (started) => started === "default",
      `gateway to restart with ${agent} launchSource back on default`,
    )

    const verifyClient = await people.owner.connect()
    try {
      const nothing = await verifyClient.agents.applyLaunchSources(randomUUID())
      assert.equal(nothing.restarting, false)
    } finally {
      verifyClient.close()
    }

    const finalWindow = await people.owner.window("chromium")
    try {
      await advancedMode(finalWindow.page, abort)
      await closeSettings(finalWindow.page, abort)
      const chip = finalWindow.page.locator(chat.modelChip).first()
      await chip.waitFor({ state: "visible", timeout: STEP_MS })
      const chipText = (await chip.textContent()) ?? ""
      assert.equal(chipText.includes("Mock"), false)

      await openMockAgentsTab(finalWindow.page)
      const row = finalWindow.page.locator(`[data-setting="${agent}-launch-source"]`)
      const toggle = row.locator('[role="switch"]')
      await waitFor(
        async () =>
          (await toggle.count()) > 0
            ? (await toggle
                .getAttribute("aria-checked", { timeout: 1_000 })
                .catch(() => null)) === "false" &&
              (await finalWindow.page
                .locator('[data-setting="launch-source-restart"]')
                .count()) === 0
            : false,
        (reverted) => reverted,
        abort,
        "Mock agents row to reflect reverted default launch source",
      )
      assert.deepEqual(finalWindow.errors(), [])
    } finally {
      await finalWindow.close()
    }
  },
)
