import assert from "node:assert/strict"
import { story } from "../../src/index.ts"
import { asApp } from "../client.ts"
import { secondProject } from "../projects.ts"
import { agentWorld } from "../world.ts"
import { WITH_WINDOW, ownerWindow } from "../window/issues-view.ts"
import { PROJECT_TAB, openProject } from "../window/projects.ts"

export default story(
  {
    rule: "PROJ-005",
    scenario: "close-keeps-the-next-close-under-the-pointer",
    needs: WITH_WINDOW,
    world: agentWorld(),
  },
  async ({ people }) => {
    const projectId = await asApp(people, (client) => secondProject(client))
    const name = await asApp(people, async (client) => {
      const listed = await client.channels.list()
      return listed.channels.find((each) => each.channelId === projectId)?.name ?? ""
    })
    const window = await ownerWindow(people)
    const page = window.page
    await openProject(page, name)

    for (let count = 0; count < 5; count += 1)
      await page.keyboard.press("ControlOrMeta+t")
    await page.waitForTimeout(400)

    const widths = () =>
      page
        .locator(PROJECT_TAB)
        .evaluateAll((tabs) =>
          tabs.map((each) => Math.round(each.getBoundingClientRect().width)),
        )
    const before = await widths()
    assert.equal(new Set(before).size, 1, `tabs are not one width: ${before.join(", ")}`)

    const middle = page.locator(PROJECT_TAB).nth(Math.floor(before.length / 2))
    await middle.click()
    await middle.locator(".project-tab-close").click()
    await page.waitForTimeout(400)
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
    await page.waitForTimeout(400)
    const afterRight = await widths()
    const rightAfter = await page.locator(PROJECT_TAB).last().boundingBox()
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
