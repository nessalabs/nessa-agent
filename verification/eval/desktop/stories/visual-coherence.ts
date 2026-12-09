import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, story, waitFor } from "../../src/index.ts"
import { collectRows, screenFindings, type MeasuredRow } from "../coherence-measure.ts"

const HOVERED = 4

async function waitForFrames(page: Page): Promise<void> {
  await page.evaluate(
    () =>
      new Promise<void>((resolve) => {
        requestAnimationFrame(() => requestAnimationFrame(() => resolve()))
      }),
  )
}

async function measureScreen(page: Page): Promise<{
  readonly rest: readonly MeasuredRow[]
  readonly hovered: readonly MeasuredRow[]
}> {
  const rest = await page.evaluate(collectRows, { scope: null })
  const hovered: MeasuredRow[] = []
  for (const row of rest.slice(0, HOVERED)) {
    await page
      .locator(`[data-coherence-row="${row.key}"]`)
      .hover({ timeout: 2_000 })
      .catch(() => {})
    await waitForFrames(page)
    const now = await page.evaluate(collectRows, { scope: null, kept: true })
    const same = now.find((each) => each.key === row.key)
    if (same) hovered.push(same)
  }
  return { rest, hovered }
}

export default story(
  {
    rule: "COHERENCE-001",
    scenario: "coherence-workspace-and-settings-rows-aligned-and-clean",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  async ({ people, abort }) => {
    const opened = await people.owner.window("chromium")
    const { page } = opened

    await page.setViewportSize({ width: 1440, height: 900 })
    await waitFor(
      () => page.locator(".workspace-window").count(),
      (count) => count >= 1,
      abort,
      "workspace window to render",
    )
    await waitForFrames(page)

    const workspace = await measureScreen(page)
    assert.deepEqual(
      screenFindings(workspace),
      [],
      `workspace coherence findings: ${JSON.stringify(screenFindings(workspace))}`,
    )

    await page.keyboard.press("ControlOrMeta+Comma")
    await waitFor(
      () => page.locator(".settings").count(),
      (count) => count >= 1,
      abort,
      "settings view to open",
    )
    await waitForFrames(page)

    const settings = await measureScreen(page)
    assert.deepEqual(
      screenFindings(settings),
      [],
      `settings coherence findings: ${JSON.stringify(screenFindings(settings))}`,
    )

    assert.deepEqual(opened.errors(), [])
  },
)
