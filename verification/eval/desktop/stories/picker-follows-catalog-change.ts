import assert from "node:assert/strict"
import type { Page } from "playwright"
import { advancedMode, gateway, mock, story, waitFor } from "../../src/index.ts"
import { closeSettings } from "../../src/window-settings.ts"
import {
  ADDED_MODEL,
  addedModel,
  addedModelOverride,
  listedWhen,
  writeOverride,
} from "../../turns/pages/catalog-override.ts"
import { chat } from "../../turns/pages/chat.ts"
import { chatRow } from "../pages/rows.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const FOCUSED_DOCK = "[data-pane-key][data-pane-focused] .workspace-dock"
const MODEL_CHIP = '[data-slot="model-level-picker-trigger"]'
const MODEL_PICKER = '[data-slot="model-level-picker"]'
const MODEL_SEARCH = '[data-slot="model-level-picker-search"] input'
const MODEL_LEVEL = `${MODEL_PICKER} [role="slider"]`
const ENGINES = ["chromium", "webkit"] as const

async function rowsFor(page: Page, displayName: string, abort: AbortSignal) {
  const chip = page.locator(FOCUSED_DOCK).locator(MODEL_CHIP)
  const picker = page.locator(MODEL_PICKER)
  if ((await picker.count()) === 0) {
    await chip.click()
    await picker.waitFor()
  }
  await page.locator(MODEL_SEARCH).fill(displayName)
  const row = page.locator(chat.modelNamed(displayName))
  await waitFor(
    () => page.locator(MODEL_SEARCH).inputValue(),
    (value) => value === displayName,
    abort,
    `picker search to hold ${displayName}`,
  )
  return row
}

export default story(
  {
    rule: "CATALOG-020",
    scenario: "picker-follows-catalog-change",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.webkit"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    assert.ok(world.gateway)
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const added = addedModelOverride().models[0]
    const before = await client.agents.list()
    assert.equal(addedModel(before), undefined, `${ADDED_MODEL} is not in the baseline`)

    const pages: Page[] = []
    let chatId: string | undefined
    for (const engine of ENGINES) {
      const window = await people.owner.window(engine)
      const page = window.page
      if (chatId === undefined)
        chatId = await createChatInWindow(
          page,
          client,
          agent,
          "open chat for catalog follow check",
          "catalog follow ready",
          abort,
        )
      else {
        const row = chatRow(page, chatId).first()
        await waitFor(
          () => row.count(),
          (count) => count > 0,
          abort,
          `chat row on ${engine}`,
        )
        await row.click()
      }
      await advancedMode(page, abort)
      await closeSettings(page, abort)
      const chip = page.locator(FOCUSED_DOCK).locator(MODEL_CHIP)
      await waitFor(
        async () => (await chip.count()) > 0 && !(await chip.isDisabled()),
        (ready) => ready,
        abort,
        `composer model chip on ${engine}`,
      )
      const row = await rowsFor(page, added.displayName, abort)
      assert.equal(await row.count(), 0, `${engine} picker lists no ${ADDED_MODEL} yet`)
      pages.push(page)
    }

    writeOverride(world.gateway.namespace, addedModelOverride())
    const after = await listedWhen(
      client,
      (listed) => addedModel(listed) !== undefined,
      abort,
      `${ADDED_MODEL} listed by the gateway`,
    )
    assert.equal(after.gatewayEpoch, before.gatewayEpoch, "the gateway did not restart")
    assert.equal(
      addedModel(after)?.agent,
      "codex",
      `${ADDED_MODEL} runs on the chat's agent`,
    )
    const listedLevels = addedModel(after)?.model.effortLevels ?? []
    const used = (await client.sessions.get({ sessionId: chatId ?? "" })).runtime?.model
    const usedName = after.items
      .flatMap((entry) => entry.models)
      .find((model) => model.modelId === used)?.displayName
    assert.ok(usedName, "the gateway lists the model in use")

    for (const [at, page] of pages.entries()) {
      const engine = ENGINES[at]
      const row = await rowsFor(page, added.displayName, abort)
      await waitFor(
        () => row.count(),
        (count) => count === 1,
        abort,
        `${engine} picker to list ${ADDED_MODEL} without a reload`,
      )
      await row.click()
      await page.locator(MODEL_PICKER).waitFor({ state: "detached" })
      await rowsFor(page, added.displayName, abort)
      assert.equal(
        Number(await page.locator(MODEL_LEVEL).getAttribute("aria-valuemax")) + 1,
        listedLevels.length,
        `${engine} picker offers the thinking levels the gateway lists`,
      )
      await (await rowsFor(page, usedName, abort)).click()
      await page.locator(MODEL_PICKER).waitFor({ state: "detached" })
    }

    writeOverride(world.gateway.namespace, { models: [], prices: [] })
    await listedWhen(
      client,
      (listed) => addedModel(listed) === undefined,
      abort,
      `${ADDED_MODEL} no longer listed by the gateway`,
    )
    for (const [at, page] of pages.entries()) {
      const engine = ENGINES[at]
      const row = await rowsFor(page, added.displayName, abort)
      await waitFor(
        () => row.count(),
        (count) => count === 0,
        abort,
        `${engine} picker to drop ${ADDED_MODEL} without a reload`,
      )
    }
  },
)
