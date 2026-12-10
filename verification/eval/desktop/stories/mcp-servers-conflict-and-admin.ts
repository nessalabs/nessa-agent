import assert from "node:assert/strict"
import { chmodSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"

const SETTINGS = ".settings"
const SETTINGS_CATEGORY = ".settings-nav-item"
const SETTINGS_TAB = '.settings-tabs [role="tab"]'

type ConfigFile = {
  agents?: {
    mcpServers?: {
      name: string
      command: string
      args?: string[]
      enabled?: boolean
    }[]
  }
}

export default story(
  {
    rule: "MCPSET-001",
    scenario: "mcp-servers-conflict-duplicates-and-non-admin",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served, "local gateway is running")
    const configPath = join(served.namespace, "config.json")
    const duplicateName = "eval-dup-mcp"

    await world.server.restart({
      whileStopped: () => {
        const config = JSON.parse(readFileSync(configPath, "utf8")) as ConfigFile
        config.agents = config.agents ?? {}
        config.agents.mcpServers = [
          { name: duplicateName, command: process.execPath, args: ["-v"], enabled: true },
          {
            name: duplicateName,
            command: process.execPath,
            args: ["--version"],
            enabled: true,
          },
        ]
        writeFileSync(configPath, JSON.stringify(config))
        chmodSync(configPath, 0o600)
      },
    })

    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened

    await page.keyboard.press("ControlOrMeta+Comma")
    await waitFor(
      () => page.locator(SETTINGS).count(),
      (count) => count > 0,
      abort,
      "Settings to open for duplicate MCP servers check",
    )
    await page.locator(SETTINGS_CATEGORY, { hasText: "Connections" }).first().click()
    const tab = page.locator(SETTINGS_TAB, { hasText: "MCP servers" }).first()
    if ((await tab.getAttribute("aria-selected")) !== "true") await tab.click()

    const group = page.locator(`[data-mcp-group="${duplicateName}"]`)
    await waitFor(
      () => group.count(),
      (count) => count === 1,
      abort,
      "duplicate MCP server group to render",
    )
    assert.ok(
      ((await group.locator("[data-mcp-shared]").textContent()) ?? "").includes(
        "2 servers share this name",
      ),
      "duplicate group reports count of servers sharing name",
    )
    assert.equal(
      await group.locator('[role="switch"]').count(),
      0,
      "duplicate group rows must be read-only with no switch",
    )

    await group.locator('[data-mcp-action="more"]').click()
    const removeFirst = page.locator('[data-mcp-action="removeFirst"]')
    await waitFor(
      () => removeFirst.count(),
      (count) => count === 1,
      abort,
      "Remove the first server menu item to appear",
    )
    await removeFirst.click()
    const confirm = page.locator('[data-mcp-confirm] [data-mcp-action="confirm"]')
    await waitFor(
      () => confirm.count(),
      (count) => count === 1,
      abort,
      "duplicate removal confirmation to open",
    )
    await confirm.click()

    const singleRow = page.locator(`[data-mcp-server="${duplicateName}"]`)
    await waitFor(
      () => singleRow.count(),
      (count) => count === 1,
      abort,
      "remaining server to become an ordinary editable row",
    )
    assert.equal(await group.count(), 0)

    const now = () => world.clock.wallNow()
    const nonAdmin = await openScriptedGatewayPage(page, {
      now,
      methods: [
        "server.health",
        "auth.session",
        "workspace.publish",
        "conversation.subscribeList",
        "conversation.unsubscribe",
        "channel.list",
        "mcpServers.list",
        "terminal.list",
        "agents.describe",
        "agents.list",
        "voice.status",
        "share.received",
        "share.candidates",
        "org.linkStatus",
        "budget.list",
        "credential.list",
        "github.status",
      ],
      handle: (method) => {
        if (method === "mcpServers.list") {
          return {
            ok: false,
            error: {
              code: "forbidden",
              message: "administrator permission required",
            },
          }
        }
        return undefined
      },
    })
    try {
      await waitFor(
        () => nonAdmin.page.locator("[data-workspace]").count(),
        (count) => count > 0,
        abort,
        "non-admin workspace to mount",
      )
      await nonAdmin.page.keyboard.press("ControlOrMeta+Comma")
      await waitFor(
        () => nonAdmin.page.locator(SETTINGS).count(),
        (count) => count > 0,
        abort,
        "non-admin Settings to open",
      )
      await nonAdmin.page
        .locator(SETTINGS_CATEGORY, { hasText: "Connections" })
        .first()
        .click()
      await nonAdmin.page
        .locator(SETTINGS_TAB, { hasText: "MCP servers" })
        .first()
        .click()
      await waitFor(
        () => nonAdmin.page.locator("[data-mcp-notice], [data-mcp-unreachable]").count(),
        (count) => count > 0,
        abort,
        "non-admin notice to render",
      )
      assert.equal(
        await nonAdmin.page.locator('[data-mcp-action="add"]').count(),
        0,
        "non-admin view must not offer Add Server",
      )
      assert.deepEqual(nonAdmin.pageErrors, [])
      assert.deepEqual(nonAdmin.consoleErrors, [])
    } finally {
      await nonAdmin.close()
    }

    assert.deepEqual(opened.errors(), [])
  },
)
