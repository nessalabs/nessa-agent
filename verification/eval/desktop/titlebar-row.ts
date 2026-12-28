import assert from "node:assert/strict"
import type { Page } from "playwright"
import type { DesktopHost } from "../src/index.ts"
import { LIGHTS_END } from "./pages/workspace.ts"

type Under = "free" | "control" | "pane"
type Act = "move" | "zoom"

interface Sample {
  readonly x: number
  readonly y: number
  readonly under: Under
  readonly name: string
  readonly presses: boolean
}

const FREE_SHARE = 0.4

async function samples(page: Page): Promise<readonly Sample[]> {
  return page.evaluate((from) => {
    const height = parseFloat(
      getComputedStyle(document.querySelector("[data-titlebar-row]") as Element).height,
    )
    const found: {
      x: number
      y: number
      under: Under
      name: string
      presses: boolean
    }[] = []
    for (const y of [4, height / 2, height - 4])
      for (let x = from + 6; x < innerWidth - 12; x += 150) {
        const element = document.elementFromPoint(x, y)
        const control = element?.closest(
          'a, button, input, textarea, select, [role="tab"], [role="separator"]',
        )
        found.push({
          x,
          y,
          under: control
            ? "control"
            : element?.closest("[data-drag-pane]")
              ? "pane"
              : "free",
          presses:
            control?.matches("a, button") === true &&
            !control.closest('[role="tab"], [aria-haspopup], [data-drag-item]'),
          name: `${element?.tagName}.${element?.getAttribute("class") ?? ""}`,
        })
      }
    return found
  }, LIGHTS_END)
}

export async function rowActsAsTitlebar(
  page: Page,
  host: DesktopHost,
  where: string,
  expected: { readonly panes?: boolean } = {},
): Promise<void> {
  await page.waitForFunction(() =>
    document
      .getAnimations()
      .every(
        (each) =>
          each.playState !== "running" ||
          each.effect?.getTiming().iterations === Infinity,
      ),
  )
  const row = await samples(page)
  const free = row.filter((each) => each.under === "free")
  const panes = row.filter((each) => each.under === "pane")
  assert.ok(
    free.length + panes.length >= row.length * FREE_SHARE,
    `${where}: ${free.length + panes.length} of ${row.length} points in the titlebar row are free to press`,
  )
  assert.equal(panes.length > 0, expected.panes === true, `${where}: panes to carry`)
  const during = async (
    sample: Sample,
    wanted: readonly Act[],
    act: () => Promise<void>,
  ) => {
    const before = (await host.asked()).windowActs.length
    await act()
    const acts = async () => (await host.asked()).windowActs.slice(before)
    const what = `${where}: ${wanted.join()} at ${sample.x},${sample.y} on ${sample.name}`
    if (wanted.length === 0) await page.waitForTimeout(40)
    for (let look = 0; look < 200 && (await acts()).length < wanted.length; look += 1)
      await page.waitForTimeout(10)
    assert.deepEqual(await acts(), wanted, what)
  }
  const drag = async ({ x, y }: Sample, back: boolean) => {
    await page.mouse.move(x, y)
    await page.mouse.down()
    await page.mouse.move(x + 6, y)
    if (back) await page.mouse.move(x, y + 300)
    await page.mouse.up()
  }
  for (const sample of free) {
    await during(sample, ["move"], () => drag(sample, false))
    await during(sample, ["zoom"], () => page.mouse.dblclick(sample.x, sample.y))
  }
  for (const sample of row.filter((each) => each.presses))
    await during(sample, [], () => drag(sample, true))
  for (const sample of panes) {
    await during(sample, [], async () => {
      await page.mouse.move(sample.x, sample.y)
      await page.mouse.down()
      await page.mouse.move(sample.x + 5, sample.y)
      await page.mouse.move(sample.x, sample.y)
      await page.mouse.up()
    })
    await during(sample, ["zoom"], () => page.mouse.dblclick(sample.x, sample.y))
  }
}
