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
import { createChatInWindow } from "../pages/workspace.ts"

const APP_MODE_KEY = "nessa.desktop.app-mode"

export default story(
  {
    rule: "APPMODE-001",
    scenario: "simple-and-advanced-composer-modes",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const window = await people.owner.window("chromium")
    const page = window.page

    const chatId = await createChatInWindow(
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
    const simplifiedFeature = page.locator(
      `${settingsPanel} [data-feature="simplified-composer"] [role="switch"]`,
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

    const dock = page.locator(".workspace-dock").first()
    const more = dock.locator(".desktop-composer-more")
    const waitRow = (inRow: boolean, what: string) =>
      waitFor(
        async () => ({
          chip: await dock
            .locator('[data-slot="model-level-picker-trigger"]:visible')
            .count(),
          more: await more.count(),
          shield: await dock
            .locator('[data-slot="composer-access-mode"]:visible')
            .count(),
          fast: await dock.locator(".desktop-composer-fast:visible").count(),
        }),
        (seen) =>
          seen.chip === (inRow ? 1 : 0) &&
          seen.more === (inRow ? 0 : 1) &&
          seen.shield === (inRow ? 1 : 0) &&
          seen.fast === (inRow ? 1 : 0),
        abort,
        what,
      )

    await advancedMode(page, abort)
    assert.equal(await modeSwitch.getAttribute("aria-checked"), "true")
    assert.equal(await terminalListed(), 1)

    await modeSwitch.click()
    await waitFor(
      () => simplifiedFeature.count(),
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
    await waitRow(false, "composer controls to fold under + in Simple mode")

    const before = await client.calls.sessions.get({ conversationId: chatId })
    const { agents } = await client.calls.agents.list()
    const runs = agents.find(
      (entry) =>
        entry.agent === before.runtime?.agent &&
        entry.models.some((model) => model.modelId === before.runtime?.model),
    )
    const target = runs?.models.find((model) => model.modelId !== before.runtime?.model)
    assert.ok(target, "the gateway lists a second model for this agent")

    await more.click()
    const modelItem = page.getByRole("menuitem", { name: /^Model/ })
    await modelItem.waitFor()
    const items = await page.getByRole("menuitem").allTextContents()
    assert.ok(items[0]?.startsWith("Attach files"))
    assert.ok(items[1]?.startsWith("Model"))
    assert.ok(items[2]?.startsWith("Access"))

    const accessItem = page.getByRole("menuitem", { name: /^Access/ })
    await accessItem.hover()
    await accessItem.press("ArrowRight").catch(() => undefined)
    const askItem = page.getByRole("menuitemradio", {
      name: "Ask for approval",
      exact: true,
    })
    await waitFor(
      () => askItem.getAttribute("aria-checked").catch(() => null),
      (checked) => checked === "true",
      abort,
      "Access submenu under + to check Ask for approval",
    )
    await page.keyboard.press("ArrowLeft").catch(() => undefined)

    await waitFor(
      () => modelItem.getAttribute("aria-disabled"),
      (disabled) => disabled !== "true",
      abort,
      "Model menu item under + to be enabled",
    )
    await modelItem.click()
    const picker = page.locator('[data-slot="model-level-picker"]')
    await picker.waitFor()
    await page
      .locator('[data-slot="model-level-picker-search"] input')
      .fill(target.displayName)
    await page
      .locator('[data-slot="model-level-picker-row"]')
      .filter({
        has: page
          .locator('[data-slot="model-level-picker-row-label"]')
          .getByText(target.displayName, { exact: true }),
      })
      .locator('[data-slot="model-level-picker-row-label"]')
      .click()
    await waitFor(
      () => picker.count(),
      (count) => count === 0,
      abort,
      "model picker to close after selection",
    )
    await waitFor(
      () =>
        page.evaluate(
          () => document.activeElement?.matches(".desktop-composer-more") === true,
        ),
      (focused) => focused,
      abort,
      "focus to return to + after closing model picker",
    )

    await agent.queueTurn({
      steps: [{ do: "text", chunks: ["model switched reply"] }, { do: "end" }],
    })
    await page.getByRole("textbox", { name: "Message" }).first().fill("use new model")
    await page.getByRole("button", { name: "Send" }).first().click()
    await waitFor(
      async () => {
        const view = await client.calls.sessions.get({ conversationId: chatId })
        return (
          view.runtime?.model === target.modelId &&
          !view.modelChange &&
          JSON.stringify(view.messages).includes("model switched reply")
        )
      },
      (done) => done,
      abort,
      `next message to run on ${target.displayName}`,
    )

    await openSettingsTab(page, abort, "Advanced", "Mode")
    await modeSwitch.click()
    await simplifiedFeature.waitFor()
    assert.equal(await simplifiedFeature.getAttribute("aria-checked"), "false")
    assert.equal(await terminalFeature.getAttribute("aria-checked"), "true")
    await waitFor(
      terminalListed,
      (count) => count === 1,
      abort,
      "Advanced mode to restore Terminal category",
    )

    await simplifiedFeature.click()
    await waitStored(
      { mode: "advanced", picks: { "simplified-composer": true } },
      "Simplified composer pick to persist",
    )
    await closeSettings(page, abort)
    await waitRow(false, "Simplified composer to fold controls under + in Advanced")

    await openSettingsTab(page, abort, "Advanced", "Mode")
    await simplifiedFeature.click()
    await waitStored({ mode: "advanced", picks: {} }, "Advanced default picks to persist")
    await closeSettings(page, abort)
    await waitRow(true, "composer row to unfold back in Advanced")
    assert.deepEqual(window.errors(), [])
  },
)
