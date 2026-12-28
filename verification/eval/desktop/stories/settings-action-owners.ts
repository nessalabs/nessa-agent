import assert from "node:assert/strict"
import { gateway, mock, openSettings, story, waitFor } from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"

const CLAUDE_TOGGLE = '[data-setting="claude-native-hooks"] [role="switch"]'
const CODEX_TOGGLE = '[data-setting="codex-native-hooks"] [role="switch"]'

export default story(
  {
    rule: "SETPAGE-001",
    scenario: "settings-native-hooks-single-pending-action-owner",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const now = () => world.clock.wallNow()

    let claudeHooks = false
    let codexHooks = false
    let writes = 0
    let releaseWrite: (() => void) | undefined

    const agentsListPayload = () => ({
      defaultAgent: "claude",
      nativeHooks: {
        claude: claudeHooks ? "on" : "off",
        codex: codexHooks ? "on" : "off",
      },
      catalog: { revision: 1, source: "baseline", overrideState: "none" },
      snapshotId: 1,
      gatewayEpoch: "0123456789abcdef0123456789abcdef",
      launchSources: [],
      runtimes: [],
      items: [
        {
          agent: "claude",
          launchSource: "default",
          defaultModel: "claude-sonnet-5",
          models: [
            {
              modelId: "claude-sonnet-5",
              displayName: "Claude Sonnet 5",
              maxContextWindowTokens: 200000,
              reasoning: true,
              imageInput: true,
              approvalModes: [
                {
                  id: "ask",
                  name: "Ask",
                  description: "Ask before actions",
                },
              ],
              effortLevels: [],
              startLevels: [],
              fastMode: false,
            },
          ],
        },
        {
          agent: "codex",
          launchSource: "default",
          defaultModel: "gpt-5.4",
          models: [
            {
              modelId: "gpt-5.4",
              displayName: "GPT-5.4",
              maxContextWindowTokens: 200000,
              reasoning: true,
              imageInput: true,
              approvalModes: [
                {
                  id: "ask",
                  name: "Ask",
                  description: "Ask before actions",
                },
              ],
              effortLevels: [],
              startLevels: [],
              fastMode: false,
            },
          ],
        },
      ],
    })

    const scripted = await openScriptedGatewayPage(baseWindow.page, {
      now,
      methods: [
        "gateway.getHealth",
        "connection.get",
        "window.publish",
        "sessions.followList",
        "follows.stop",
        "projects.list",
        "mcpServers.list",
        "terminals.list",
        "agents.listDetails",
        "agents.list",
        "agents.setNativeHooks",
        "voice.getStatus",
        "shares.listReceived",
        "shares.getCandidates",
        "organization.getLink",
        "budgets.list",
        "credentials.list",
        "github.getStatus",
      ],
      handle: (method, params) => {
        if (method === "agents.list") {
          return { ok: true, payload: agentsListPayload() }
        }
        if (method === "agents.setNativeHooks") {
          writes += 1
          const input = (params ?? {}) as {
            requestId?: string
            agent?: string
            enabled?: boolean
          }
          const agent = String(input.agent ?? "claude")
          const enabled = Boolean(input.enabled)
          const requestId = String(input.requestId ?? "req")
          return new Promise((resolve) => {
            releaseWrite = () => {
              if (agent === "claude") claudeHooks = enabled
              if (agent === "codex") codexHooks = enabled
              resolve({ ok: true, payload: { requestId, agent, enabled } })
            }
          })
        }
        return undefined
      },
    })

    try {
      const { page } = scripted
      await waitFor(
        () => page.locator("[data-workspace]").count(),
        (count) => count > 0,
        abort,
        "workspace to mount before opening Settings",
      )
      await openSettings(page, abort, "Privacy and permissions")

      const claude = page.locator(CLAUDE_TOGGLE)
      const codex = page.locator(CODEX_TOGGLE)
      await waitFor(
        async () => (await claude.count()) === 1 && (await codex.count()) === 1,
        (ready) => ready,
        abort,
        "native hook switches for Claude and Codex to render",
      )
      assert.equal(await claude.getAttribute("aria-checked"), "false")
      assert.equal(await codex.getAttribute("aria-checked"), "false")

      await claude.evaluate((element: HTMLElement) => {
        element.click()
        element.click()
      })
      await waitFor(
        () => Promise.resolve(writes),
        (count) => count === 1,
        abort,
        "first native hooks save request to be sent",
      )
      assert.equal(writes, 1, "rapid double-click must admit only one pending save")
      assert.equal(
        await codex.isDisabled(),
        true,
        "peer native hooks toggle must be disabled while save is in flight",
      )
      assert.equal(
        await claude.isDisabled(),
        true,
        "active native hooks toggle must be disabled while save is in flight",
      )

      releaseWrite?.()
      await waitFor(
        async () => ((await claude.count()) > 0 ? !(await claude.isDisabled()) : false),
        (enabled) => enabled,
        abort,
        "Claude native hooks switch to re-enable after save settles",
      )
      assert.equal(await claude.getAttribute("aria-checked"), "true")
      assert.equal(await codex.isDisabled(), false)
      assert.equal(writes, 1)

      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
