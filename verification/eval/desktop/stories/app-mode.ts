import assert from "node:assert/strict"
import {
  advancedMode,
  gateway,
  mock,
  openSettingsTab,
  story,
  waitFor,
} from "../../src/index.ts"
import { closeSettings, settingsPanel } from "../../src/window-settings.ts"
import { ACCESS_VALUES, chat } from "../../turns/pages/chat.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const APP_MODE_KEY = "nessa.desktop.app-mode"

export default story(
  {
    rule: "APPMODE-001",
    scenario: "simple-and-advanced-modes",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const window = await people.owner.window("chromium")
    const page = window.page

    await createChatInWindow(
      page,
      client,
      agent,
      "start app mode check",
      "mode ready",
      abort,
    )

    const modeSwitch = page.locator(
      `${settingsPanel} [data-setting="advanced-mode"] [role="switch"]`,
    )
    const autoFeature = page.locator(
      `${settingsPanel} [data-feature="auto-approval-start"] [role="switch"]`,
    )
    const terminalFeature = page.locator(
      `${settingsPanel} [data-feature="terminal-settings"] [role="switch"]`,
    )
    const terminalListed = () =>
      page
        .locator(".settings-nav-item:not(.settings-result)")
        .filter({ hasText: /^Terminal$/ })
        .count()
    const stored = () =>
      page.evaluate(
        (key) => JSON.parse(localStorage.getItem(key) ?? "null") as unknown,
        APP_MODE_KEY,
      )
    const waitStored = (expected: unknown, what: string) =>
      waitFor(
        stored,
        (now) => JSON.stringify(now) === JSON.stringify(expected),
        abort,
        what,
      )

    const newChatStartsIn = async (value: string) => {
      await page
        .getByRole("button", { name: /^New chat/ })
        .first()
        .click()
      const home = page.locator(".workspace-pane-home").locator(chat.accessShield)
      await waitFor(
        async () =>
          (await home.count()) > 0 ? home.getAttribute("data-access-mode") : null,
        (mode) => mode === value,
        abort,
        `a new chat to start in ${value}`,
      )
    }

    await advancedMode(page, abort)
    assert.equal(await modeSwitch.getAttribute("aria-checked"), "true")
    assert.equal(await terminalListed(), 1)

    await modeSwitch.click()
    await waitFor(
      () => autoFeature.count(),
      (count) => count === 0,
      abort,
      "Simple mode to hide feature switches",
    )
    await waitFor(
      terminalListed,
      (count) => count === 0,
      abort,
      "Simple mode to hide Terminal category",
    )
    await waitStored({ mode: "simple", picks: {} }, "Simple mode to persist")
    await closeSettings(page, abort)
    await newChatStartsIn(ACCESS_VALUES.auto)

    await openSettingsTab(page, abort, "Advanced", "Mode")
    await modeSwitch.click()
    await autoFeature.waitFor()
    assert.equal(await autoFeature.getAttribute("aria-checked"), "false")
    assert.equal(await terminalFeature.getAttribute("aria-checked"), "true")
    await waitFor(
      terminalListed,
      (count) => count === 1,
      abort,
      "Advanced mode to restore Terminal category",
    )

    await autoFeature.click()
    await waitStored(
      { mode: "advanced", picks: { "auto-approval-start": true } },
      "the starting access pick to persist",
    )
    await closeSettings(page, abort)
    await newChatStartsIn(ACCESS_VALUES.auto)

    await openSettingsTab(page, abort, "Advanced", "Mode")
    await autoFeature.click()
    await waitStored({ mode: "advanced", picks: {} }, "Advanced default picks to persist")
    await closeSettings(page, abort)
    await newChatStartsIn(ACCESS_VALUES.ask)
    assert.deepEqual(window.errors(), [])
  },
)
