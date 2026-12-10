import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { readFileSync } from "node:fs"
import { basename, join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { closeSettings } from "../../src/window-settings.ts"
import { createChatInWindow, sendAndExpectReply } from "../pages/workspace.ts"

const SETTINGS = ".settings-shell"
const SETTINGS_CATEGORY = ".settings-nav-item"
const SETTINGS_TAB = '.settings-tabs [role="tab"]'
const MCP_FORM = "[data-mcp-form]"
const MCP_VARIABLE_ADDED = "[data-mcp-variable-key]"
const MCP_SECRET = "[data-mcp-secret]"
const MCP_SECRET_STORED = "[data-mcp-secret-stored]"
const MCP_COMMAND = "[data-mcp-command]"

type ConfigFile = {
  readonly agents?: {
    readonly mcpServers?: readonly {
      readonly name: string
      readonly env?: Readonly<Record<string, string>>
    }[]
  }
}

export default story(
  {
    rule: "MCPSET-001",
    scenario: "mcp-server-add-edit-preserve-secret-and-remove",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served, "local gateway is running")
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const opened = await people.owner.window("chromium")
    const page = opened.page

    await createChatInWindow(
      page,
      client,
      agent,
      "open chat for mcp settings check",
      "mcp settings check ready",
      abort,
    )

    const name = `eval-mcp-${randomUUID().slice(0, 8)}`
    const variable = "EVAL_MCP_TOKEN"
    const secretValue = randomUUID()
    const configPath = join(served.namespace, "config.json")
    const readStoredServer = () => {
      const parsed = JSON.parse(readFileSync(configPath, "utf8")) as ConfigFile
      return (parsed.agents?.mcpServers ?? []).find((server) => server.name === name)
    }

    if ((await page.locator(SETTINGS).count()) === 0) {
      await page.keyboard.press("ControlOrMeta+Comma")
    }
    await waitFor(
      () => page.locator(SETTINGS).count(),
      (count) => count > 0,
      abort,
      "Settings to open",
    )
    await page.locator(SETTINGS_CATEGORY, { hasText: "Connections" }).click()
    await page.locator(SETTINGS_TAB, { hasText: "MCP servers" }).click()
    await waitFor(
      () => page.locator('[data-mcp-servers="listed"]').count(),
      (count) => count > 0,
      abort,
      "Connections MCP servers list to load",
    )
    assert.equal(
      await page.locator('[data-vault-dialog="unlock"]').isVisible(),
      false,
      "opening Connections does not prompt for vault passphrase",
    )

    const historyButtons = await page
      .locator(".workspace-titlebar, .settings-titlebar")
      .evaluateAll((bars) =>
        bars.flatMap((bar) =>
          Array.from(bar.querySelectorAll("button"))
            .map((button) => button.getAttribute("aria-label") ?? "")
            .filter((label) => label === "Back" || label === "Forward"),
        ),
      )
    assert.deepEqual(historyButtons, [], "Settings titlebar has no Back/Forward history")

    const tab = page.locator(SETTINGS_TAB, { hasText: "MCP servers" })
    if ((await tab.getAttribute("aria-selected")) !== "true") {
      await tab.click()
    }

    await page.getByRole("button", { name: "Add Server…", exact: true }).click()
    const form = page.locator(MCP_FORM)
    await waitFor(
      () => form.count(),
      (count) => count > 0,
      abort,
      "Add Server form to open",
    )
    await form.getByLabel("Name", { exact: true }).fill(name)
    await form.getByLabel("Command", { exact: true }).fill(process.execPath)
    await form.getByRole("switch", { name: "Use in new conversations" }).click()
    await form.getByRole("button", { name: "Add Variable", exact: true }).click()
    const added = form.locator(MCP_VARIABLE_ADDED).last()
    await added.getByLabel("Variable name", { exact: true }).fill(variable)
    await added.locator(MCP_SECRET).fill(secretValue)
    await form.getByRole("button", { name: "Save", exact: true }).click()

    const row = page.locator(`[data-mcp-server="${name}"]`)
    await waitFor(
      async () => (await row.count()) > 0 && (await row.isVisible()),
      (visible) => visible,
      abort,
      `MCP server row ${name} to appear`,
    )
    assert.equal(
      await row.locator('[data-slot="settings-row-detail"]').innerText(),
      "Local · 1 variable",
      "MCP row detail summarizes local server and 1 variable",
    )
    assert.equal(
      await row.locator('[role="switch"]').getAttribute("aria-checked"),
      "false",
      "MCP row switch reflects saved off state",
    )
    assert.equal(
      readStoredServer()?.env?.[variable],
      secretValue,
      "config.json persists secret variable verbatim",
    )
    assert.equal(
      (await page.content()).includes(secretValue),
      false,
      "secret value is never rendered in the page HTML after save",
    )

    const openRowMenu = async (item: string) => {
      await page.getByRole("button", { name: `More for ${name}`, exact: true }).click()
      const menuItem = page
        .locator(`[data-mcp-menu="${name}"]`)
        .getByRole("menuitem", { name: item, exact: true })
      await waitFor(
        () => menuItem.count(),
        (count) => count > 0,
        abort,
        `MCP row menu item ${item} to appear`,
      )
      await menuItem.click()
    }

    await openRowMenu("Edit…")
    await waitFor(
      () => form.count(),
      (count) => count > 0,
      abort,
      "Edit MCP server form to open",
    )
    assert.equal(
      await form.locator('[data-mcp-field="command"]').count(),
      0,
      "edit form does not expose command as an editable field",
    )
    assert.equal(
      await form.locator(MCP_COMMAND).innerText(),
      basename(process.execPath),
      "edit form displays read-only command basename",
    )
    const kept = form.locator(`[data-mcp-variable="${variable}"]`)
    assert.equal(
      await kept.locator(MCP_SECRET_STORED).count(),
      1,
      "existing secret variable is shown as stored",
    )
    await kept.getByRole("button", { name: `Replace the value of ${variable}` }).click()
    await kept.locator(MCP_SECRET).fill("")
    await form.getByRole("button", { name: "Save", exact: true }).click()
    await waitFor(
      () => form.count(),
      (count) => count === 0,
      abort,
      "Edit form to close after saving",
    )
    assert.equal(
      readStoredServer()?.env?.[variable],
      secretValue,
      "saving with empty Replace preserves the stored secret value",
    )

    await openRowMenu("Remove…")
    const confirmRemove = page.locator('[data-mcp-action="confirm"]')
    await waitFor(
      () => confirmRemove.count(),
      (count) => count > 0,
      abort,
      "Remove confirmation button to appear",
    )
    await confirmRemove.click()
    await waitFor(
      () => row.count(),
      (count) => count === 0,
      abort,
      `MCP server row ${name} to detach after Remove`,
    )
    assert.equal(
      readStoredServer(),
      undefined,
      "config.json no longer contains removed MCP server",
    )

    await closeSettings(page, abort)
    await sendAndExpectReply(
      page,
      agent,
      "follow-up after mcp server edits",
      "answered after mcp server edits",
      abort,
    )

    assert.deepEqual(opened.errors(), [])
  },
)
