import assert from "node:assert/strict"
import { story, waitFor } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, ownerWindow } from "../window/issues-view.ts"
import { PROJECT_TAB, openProject, tabIds } from "../window/projects.ts"
import { everyProject } from "../../src/client-steps.ts"

export default story(
  {
    rule: "PROJ-005",
    scenario: "close-keeps-the-next-close-under-the-pointer",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people, abort }) => {
    const projectId = await asApp(people, (client) => secondProject(client))
    const name = await asApp(people, async (client) => {
      const listed = await everyProject(client)
      return listed.channels.find((each) => each.channelId === projectId)?.name ?? ""
    })
    const window = await ownerWindow(people)
    const page = window.page
    await openProject(page, name)

    await page.keyboard.press("ControlOrMeta+t")
    const opened = await waitFor(
      () => tabIds(page),
      (ids) => ids.length === 2,
      AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
      "the lead and the first new tab to show",
    )
    const initial = opened.length
    const added = 6
    for (let count = 0; count < added; count += 1)
      await page.keyboard.press("ControlOrMeta+t")
    await waitFor(
      () => tabIds(page),
      (ids) => ids.length === initial + added,
      abort,
      `all ${added} new tabs to open`,
    )

    const widths = () =>
      page
        .locator(PROJECT_TAB)
        .evaluateAll((tabs) =>
          tabs.map((each) => Math.round(each.getBoundingClientRect().width)),
        )
    const before = await waitFor(
      widths,
      (ws) =>
        ws.length === initial + added && new Set(ws).size === 1 && (ws[0] ?? 0) > 40,
      AbortSignal.any([abort, AbortSignal.timeout(5_000)]),
      "new tabs to settle to one width",
    )
    assert.equal(new Set(before).size, 1, `tabs are not one width: ${before.join(", ")}`)

    const middle = page.locator(PROJECT_TAB).nth(Math.floor(before.length / 2))
    await middle.click()
    await middle.locator(".project-tab-close").click()
    await waitFor(
      () => tabIds(page),
      (ids) => ids.length === before.length - 1,
      abort,
      "middle tab to close",
    )
    const afterMiddle = await widths()
    assert.equal(
      new Set(afterMiddle).size,
      1,
      `tabs lost uniform width after middle close: ${afterMiddle.join(", ")}`,
    )
    assert.equal(
      afterMiddle[0],
      before[0],
      `closing a middle tab resized the rest from ${before[0]} to ${afterMiddle[0]}`,
    )

    const rightBefore = await page.locator(PROJECT_TAB).last().boundingBox()
    await page.locator(PROJECT_TAB).last().hover()
    await page.locator(PROJECT_TAB).last().locator(".project-tab-close").click()
    await waitFor(
      () => tabIds(page),
      (ids) => ids.length === afterMiddle.length - 1,
      abort,
      "rightmost tab to close",
    )
    const settledRight = await waitFor(
      async () => {
        const ws = await widths()
        const box = await page.locator(PROJECT_TAB).last().boundingBox()
        return { ws, box }
      },
      ({ ws, box }) =>
        ws.length === afterMiddle.length - 1 &&
        new Set(ws).size === 1 &&
        (ws[0] ?? 0) >= (afterMiddle[0] ?? 0) &&
        (!rightBefore ||
          (box !== null &&
            Math.abs(rightBefore.x + rightBefore.width - (box.x + box.width)) <=
              ws.length)),
      AbortSignal.any([abort, AbortSignal.timeout(5_000)]),
      "remaining tabs to settle to the strip end after rightmost close",
    )
    const afterRight = settledRight.ws
    const rightAfter = settledRight.box
    assert.equal(new Set(afterRight).size, 1)
    assert.ok(
      (afterRight[0] ?? 0) >= (afterMiddle[0] ?? 0),
      `closing rightmost tab shrank rest: ${afterMiddle[0]} -> ${afterRight[0]}`,
    )
    if (rightBefore && rightAfter) {
      assert.ok(
        Math.abs(rightBefore.x + rightBefore.width - (rightAfter.x + rightAfter.width)) <=
          afterRight.length,
        "closing rightmost tab shifted the strip end",
      )
    }
    assert.deepEqual(window.errors(), [])
  },
)
