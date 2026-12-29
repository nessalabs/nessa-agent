import assert from "node:assert/strict"
import { advancedMode, gateway, mock, story, waitFor } from "../../src/index.ts"
import { closeSettings } from "../../src/window-settings.ts"
import { ACCESS_VALUES, chat, pickAccessMode } from "../../turns/pages/chat.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const FOCUSED_DOCK = "[data-pane-key][data-pane-focused] .workspace-dock"
const MODEL_STARS = '[data-slot="model-level-picker-star"]'
const MODEL_FAST = '[data-slot="model-level-picker-foot"] [aria-pressed]'

export default story(
  {
    rule: "PICKER-001",
    scenario: "star-short-list-level-and-switch-model",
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
    const chip = dock.locator(chat.modelChip)
    await waitFor(
      async () => (await chip.count()) > 0 && !(await chip.isDisabled()),
      (ready) => ready,
      abort,
      "composer model chip to be enabled",
    )

    const before = await client.sessions.get({ sessionId: chatId })
    const { items: agents } = await client.agents.list()
    const runs = agents.find(
      (entry) =>
        entry.agent === before.runtime?.agent &&
        entry.models.some((model) => model.modelId === before.runtime?.model),
    )
    const current = runs?.models.find((model) => model.modelId === before.runtime?.model)
    const target =
      current &&
      runs?.models.find(
        (model) => model.modelId !== current.modelId && model.effortLevels.length >= 2,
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
      await pickAccessMode(page, dock, startMode, abort)
      await waitFor(
        async () => (await client.sessions.get({ sessionId: chatId })).approvalMode,
        (mode) => mode === startMode,
        abort,
        `chat access mode to switch to ${startMode}`,
      )
    }
    const endMode: "ask" | "auto" = offered(target.modelId).includes(startMode)
      ? startMode
      : "ask"

    const picker = page.locator(chat.modelPicker)
    const row = (name = target.displayName) => picker.locator(chat.modelNamed(name))
    const star = () => row().locator("..").locator(MODEL_STARS)
    const pageShown = () => picker.getAttribute("data-page")
    const waitClosed = (what: string) =>
      waitFor(
        () => picker.count(),
        (count) => count === 0,
        abort,
        what,
      )
    const waitStar = (pressed: "true" | "false") =>
      waitFor(
        () => star().getAttribute("aria-pressed"),
        (now) => now === pressed,
        abort,
        `the star to read ${pressed}`,
      )

    await chip.click()
    await picker.waitFor()
    assert.equal(await pageShown(), "catalog", "nothing starred opens every model")
    await picker.locator(chat.modelSearch).fill(target.displayName)
    await row().hover()
    const place = await row().boundingBox()
    await star().click()
    await waitStar("true")
    assert.deepEqual(await row().boundingBox(), place, "starring moves nothing")
    assert.equal(await pageShown(), "catalog")
    await picker.locator(chat.modelSearch).fill("")
    await page.keyboard.press("Escape")
    await waitClosed("Escape to close model picker after starring")

    await chip.click()
    await picker.waitFor()
    assert.equal(await pageShown(), "short", "a starred model opens the short list")
    assert.deepEqual(
      (
        await picker
          .locator(chat.modelOption)
          .evaluateAll((rows) => rows.map((each) => each.getAttribute("aria-label")))
      ).sort(),
      [current.displayName, target.displayName].sort(),
      "the short list holds the starred model and the one in use",
    )
    await row().click()
    await waitClosed("choosing a model to close the picker")

    const chipSays = () => chip.getAttribute("aria-label")
    await waitFor(
      chipSays,
      (label) => label?.includes(target.displayName) === true,
      abort,
      `the chip to name ${target.displayName}`,
    )
    await chip.click()
    await picker.waitFor()
    const slider = page.locator(chat.modelLevel)
    const levelNow = () => slider.getAttribute("aria-valuetext")
    await slider.focus()
    await page.keyboard.press("Home")
    const least = await levelNow()
    await page.keyboard.press("ArrowRight")
    const chosenLevel = await waitFor(
      levelNow,
      (level) => level !== null && level !== least,
      abort,
      "the thinking level to move one step",
    )
    assert.equal(await picker.count(), 1, "the slider keeps the picker open")
    const named = `Change model, currently ${target.displayName}, ${chosenLevel}`
    await waitFor(
      chipSays,
      (label) => label === named,
      abort,
      "the chip to say the level",
    )
    assert.equal(
      await picker.locator(MODEL_FAST).isDisabled(),
      !target.fastMode,
      `Fast availability matches ${target.displayName}`,
    )
    await page.keyboard.press("Escape")
    await waitClosed("Escape to close model picker after the level")
    assert.equal(await chipSays(), named, "closing keeps the level")

    const preSendView = await client.sessions.get({ sessionId: chatId })
    const seen = new Set(preSendView.messages.map((message) => message.turnId))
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
        const view = await client.sessions.get({ sessionId: chatId })
        return (
          view.runtime?.model === target.modelId &&
          !view.modelChange &&
          view.messages.some(
            (message) => !seen.has(message.turnId) && message.status === "completed",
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

    const afterView = await client.sessions.get({ sessionId: chatId })
    assert.equal(afterView.approvalMode, endMode)

    const stepped = endMode !== startMode ? "This chat uses Ask for approval." : undefined
    const accessButton = dock.locator(chat.accessShield)
    const readTooltip = async () =>
      (await accessButton.count()) > 0
        ? ((await accessButton.getAttribute("data-tooltip")) ?? "")
        : ""
    if (stepped) {
      await waitFor(
        readTooltip,
        (text) => text === stepped,
        abort,
        "access shield tooltip to confirm Ask",
      )
    } else {
      assert.equal((await readTooltip()).includes("This chat uses"), false)
    }
    assert.equal(await dock.locator(chat.composerSaid).count(), 0)
    assert.equal(
      await accessButton.getAttribute("data-access-mode"),
      ACCESS_VALUES[endMode],
    )
    assert.equal(await chip.getAttribute("aria-label"), named)

    await chip.click()
    await picker.waitFor()
    await picker.locator(chat.modelEvery).click()
    await waitFor(pageShown, (page) => page === "catalog", abort, "All models to open")
    await picker.locator(chat.modelTab("starred")).click()
    await row().hover()
    await star().click()
    await waitStar("false")
    assert.equal(
      await row().count(),
      1,
      "an unstarred model stays until the list reopens",
    )
    await page.keyboard.press("Escape")
    await waitClosed("Escape to close model picker after unstarring")

    await chip.click()
    await picker.waitFor()
    assert.equal(await pageShown(), "catalog", "nothing starred opens every model again")
    await page.keyboard.press("Escape")
    await waitClosed("Escape to close model picker at end")

    assert.deepEqual(window.errors(), [])
  },
)
