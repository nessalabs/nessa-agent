import assert from "node:assert/strict"
import { advancedMode, gateway, mock, story, waitFor } from "../../src/index.ts"
import { closeSettings } from "../../src/window-settings.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const FOCUSED_DOCK = "[data-pane-key][data-pane-focused] .workspace-dock"
const MODEL_CHIP = '[data-slot="model-level-picker-trigger"]'
const MODEL_PICKER = '[data-slot="model-level-picker"]'
const MODEL_SEARCH = '[data-slot="model-level-picker-search"] input'
const MODEL_OPTION = '[data-slot="model-level-picker-row"]'
const MODEL_OPTION_LABEL = '[data-slot="model-level-picker-row-label"]'
const MODEL_RAIL = '[data-slot="model-level-picker-rail-item"]'
const MODEL_BAR = '[data-slot="model-level-picker-bar"]'
const MODEL_STAR = '[data-slot="model-level-picker-star"]'
const COMPOSER_FAST = ".desktop-composer-fast"
const ACCESS_BUTTON = '[data-slot="composer-access-mode"]'
const COMPOSER_SAID =
  ".desktop-composer > :not(.desktop-composer-body, .desktop-composer-row, .desktop-composer-wake), .desktop-composer [role=status], .desktop-composer [role=alert], .desktop-composer [aria-live]"

const ACCESS_LABEL: Readonly<Record<"ask" | "auto" | "full", string>> = {
  ask: "Ask for approval",
  auto: "Auto approval",
  full: "Full access",
}

const ACCESS_VALUE: Readonly<Record<"ask" | "auto" | "full", string>> = {
  ask: "ask-approval",
  auto: "auto-approval",
  full: "full-access",
}

export default story(
  {
    rule: "PICKER-001",
    scenario: "star-swipe-level-and-switch-model",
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
      "open chat for model picker check",
      "model picker ready",
      abort,
    )

    await advancedMode(page, abort)
    await closeSettings(page, abort)

    const dock = page.locator(FOCUSED_DOCK)
    const chip = dock.locator(MODEL_CHIP)
    await waitFor(
      async () => (await chip.count()) > 0 && !(await chip.isDisabled()),
      (ready) => ready,
      abort,
      "composer model chip to be enabled",
    )

    const before = await client.conversation.read(chatId)
    const { agents } = await client.agents.list()
    const runs = agents.find(
      (entry) =>
        entry.agent === before.runtime?.agent &&
        entry.models.some((model) => model.modelId === before.runtime?.model),
    )
    const current = runs?.models.find((model) => model.modelId === before.runtime?.model)
    const barsOf = (model: { readonly effortLevels: readonly string[] }) =>
      model.effortLevels.filter((level) => level !== "none")
    const target =
      current &&
      runs?.models.find(
        (model) => model.modelId !== current.modelId && barsOf(model).length >= 2,
      )
    assert.ok(
      current && target,
      "the gateway lists a second model with thinking levels for this agent",
    )

    const offered = (modelId: string) =>
      agents
        .flatMap((entry) => entry.models)
        .find((model) => model.modelId === modelId)
        ?.approvalModes?.map((choice) => choice.id) ?? ["ask"]
    const startMode: "ask" | "auto" = offered(current.modelId).includes("auto")
      ? "auto"
      : "ask"
    if (before.approvalMode !== startMode) {
      await dock.locator(ACCESS_BUTTON).click()
      await page
        .getByRole("menuitemradio", { name: ACCESS_LABEL[startMode], exact: true })
        .click()
      await waitFor(
        async () => (await client.conversation.read(chatId)).approvalMode,
        (mode) => mode === startMode,
        abort,
        `chat access mode to switch to ${startMode}`,
      )
    }
    const endMode: "ask" | "auto" = offered(target.modelId).includes(startMode)
      ? startMode
      : "ask"

    const picker = page.locator(MODEL_PICKER)
    const row = () =>
      page.locator(MODEL_OPTION).filter({
        has: page
          .locator(MODEL_OPTION_LABEL)
          .getByText(target.displayName, { exact: true }),
      })
    const waitClosed = (what: string) =>
      waitFor(
        () => picker.count(),
        (count) => count === 0,
        abort,
        what,
      )

    await chip.click()
    await picker.waitFor()
    await page.locator(MODEL_SEARCH).fill(target.displayName)
    await waitFor(
      () => row().count(),
      (count) => count === 1,
      abort,
      `${target.displayName} row to match search`,
    )
    await row().hover()
    const firstStar = row().locator(MODEL_STAR)
    await firstStar.click()
    assert.equal(await firstStar.getAttribute("aria-pressed"), "true")
    await page.locator(MODEL_SEARCH).fill("")
    await page.keyboard.press("Escape")
    await waitClosed("Escape to close model picker after starring")

    await chip.click()
    await picker.waitFor()
    const starredRail = page.locator(`${MODEL_RAIL}[data-filter="starred"]`)
    await waitFor(
      () => starredRail.count(),
      (count) => count > 0,
      abort,
      "Starred rail item to mount",
    )
    assert.equal(
      await starredRail.getAttribute("aria-current"),
      "true",
      "picker opens on Starred when a model is starred",
    )
    assert.equal(await row().count(), 1, "Starred lists the starred model once")
    assert.notEqual(await row().getAttribute("aria-disabled"), "true")

    const litCount = () => row().locator(`${MODEL_BAR}[data-lit]`).count()
    const totalBars = await row().locator(MODEL_BAR).count()
    const litBefore = await litCount()
    const up = litBefore < totalBars
    const sign = up ? -1 : 1
    await row().hover()
    await Promise.all(Array.from({ length: 4 }, () => page.mouse.wheel(sign * 16, 0)))
    const litAfter = litBefore + (up ? 1 : -1)
    await waitFor(
      litCount,
      (count) => count === litAfter,
      abort,
      `sideways swipe to move ${target.displayName} thinking bars to ${litAfter}`,
    )
    assert.equal(await picker.count(), 1, "sideways swipe keeps model picker open")

    const barLevel = async (bar: ReturnType<typeof row>) =>
      (await bar.getAttribute("aria-label"))?.split(", ").at(-1)
    const chipSays = (level: string | undefined) =>
      `Change model, currently ${target.displayName}, ${level}`
    const waitChipLabel = (expected: string, what: string) =>
      waitFor(
        async () => ((await chip.count()) > 0 ? chip.getAttribute("aria-label") : null),
        (label) => label === expected,
        abort,
        what,
      )

    const lastBar = row().locator(MODEL_BAR).last()
    const lastLevel = await barLevel(lastBar)
    await lastBar.click()
    await waitChipLabel(chipSays(lastLevel), `bar click to stage ${lastLevel}`)
    assert.equal(await picker.count(), 1, "bar click keeps model picker open")
    assert.equal(await row().getAttribute("aria-selected"), "true")

    const firstBar = row().locator(MODEL_BAR).first()
    const chosenLevel = await barLevel(firstBar)
    await firstBar.click()
    const named = chipSays(chosenLevel)
    await waitChipLabel(named, `second bar click to stage ${chosenLevel}`)
    assert.equal(await picker.count(), 1, "second bar click keeps model picker open")

    await row().locator(MODEL_OPTION_LABEL).click()
    await waitClosed("clicking model name to close model picker")
    await waitChipLabel(named, "model name click to keep staged level")

    const fast = dock.locator(COMPOSER_FAST)
    assert.equal(
      await fast.isDisabled(),
      !target.fastMode,
      `Fast availability matches ${target.displayName}`,
    )

    const preSendView = await client.conversation.read(chatId)
    const seen = new Set(preSendView.messages.map((message) => message.executionId))
    await agent.queueTurn({
      steps: [{ do: "text", chunks: ["model=${configuration.model}"] }, { do: "end" }],
    })
    await dock
      .getByRole("textbox", { name: "Message" })
      .first()
      .fill("run switched model")
    await dock.getByRole("button", { name: "Send" }).first().click()

    await waitFor(
      async () => {
        const view = await client.conversation.read(chatId)
        return (
          view.runtime?.model === target.modelId &&
          !view.modelChange &&
          view.messages.some(
            (message) => !seen.has(message.executionId) && message.status === "completed",
          )
        )
      },
      (done) => done,
      abort,
      `next turn to run on ${target.displayName}`,
    )
    await waitFor(
      () => page.getByText(`model=${target.modelId}`).count(),
      (count) => count > 0,
      abort,
      `reply confirming ${target.modelId} to appear in window`,
    )

    const afterView = await client.conversation.read(chatId)
    assert.equal(afterView.approvalMode, endMode)

    const stepped =
      endMode !== startMode
        ? `Access is now Ask for approval. This model doesn’t offer ${startMode === "auto" ? "Auto approval" : "Full access"} here.`
        : undefined
    const accessButton = dock.locator(ACCESS_BUTTON)
    const readTooltip = async () =>
      (await accessButton.count()) > 0
        ? ((await accessButton.getAttribute("data-tooltip")) ?? "")
        : ""
    if (stepped) {
      await waitFor(
        readTooltip,
        (text) => text === stepped,
        abort,
        "access shield tooltip to announce step down to Ask",
      )
    } else {
      assert.equal((await readTooltip()).includes("Access is now"), false)
    }
    assert.equal(await dock.locator(COMPOSER_SAID).count(), 0)
    assert.equal(
      await accessButton.getAttribute("data-access-mode"),
      ACCESS_VALUE[endMode],
    )
    assert.equal(await chip.getAttribute("aria-label"), named)

    await chip.click()
    await picker.waitFor()
    const starButton = () => row().locator(MODEL_STAR)
    await row().hover()
    await starButton().click()
    await waitFor(
      async () =>
        (await starButton().count()) > 0
          ? starButton().getAttribute("aria-pressed")
          : null,
      (pressed) => pressed === "false",
      abort,
      "unstarring model on Starred tab",
    )
    assert.equal(await row().count(), 1, "unstarred model stays on Starred until closed")
    assert.equal(await starButton().isVisible(), true)
    const starredText = (await starredRail.textContent()) ?? ""
    assert.match(starredText, /\D0\s*$/, "Starred rail count updates to 0")

    await starButton().click()
    await waitFor(
      async () =>
        (await starButton().count()) > 0
          ? starButton().getAttribute("aria-pressed")
          : null,
      (pressed) => pressed === "true",
      abort,
      "re-starring model on Starred tab",
    )
    await starButton().click()
    await waitFor(
      async () =>
        (await starButton().count()) > 0
          ? starButton().getAttribute("aria-pressed")
          : null,
      (pressed) => pressed === "false",
      abort,
      "unstarring model a second time",
    )
    await page.keyboard.press("Escape")
    await waitClosed("Escape to close model picker after unstarring")

    await chip.click()
    await picker.waitFor()
    await starredRail.click()
    await waitFor(
      () => row().count(),
      (count) => count === 0,
      abort,
      "unstarred model to leave Starred on reopen",
    )
    await page.keyboard.press("Escape")
    await waitClosed("Escape to close model picker at end")

    assert.deepEqual(window.errors(), [])
  },
)
