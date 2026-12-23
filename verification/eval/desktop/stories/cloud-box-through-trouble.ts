import assert from "node:assert/strict"
import type { Page } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { pretendBoxCloud } from "../pretend-box-cloud.ts"
import { createNewProject } from "../pages/new-project.ts"

const PROJECT = "Studio notes"
const BOX_MS = 120_000

async function openWhereItRuns(page: Page, projectId: string) {
  await page
    .locator(".workspace-sidebar nav")
    .getByText(PROJECT, { exact: true })
    .first()
    .hover()
  await page.locator(`[data-channel-settings-open="${projectId}"]`).click()
  const sheet = page.locator("[data-channel-settings]")
  await sheet.locator('[data-channel-settings-tab="where"]').click()
  return {
    pick: () => sheet.locator('[data-channel-place="cloud"]').click(),
    again: () => sheet.locator('[data-place-action="retry"]').click(),
    said: async () => {
      const note = sheet.locator("[data-channel-place-note]")
      return (await note.count()) > 0 ? note.innerText() : ""
    },
    phase: () =>
      sheet
        .locator("[data-channel-place-phase]")
        .getAttribute("data-channel-place-phase"),
    where: () => sheet.locator("[data-channel-where]").getAttribute("data-channel-where"),
  }
}

export default story(
  {
    rule: "BOXMACHINE-011",
    scenario: "one-machine-however-the-cloud-answers",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const cloud = pretendBoxCloud()
    try {
      await world.server.restart({ env: cloud.environment })
      const client = await people.owner.app()
      const windowHandle = await people.owner.window("chromium", { host: "desktop" })
      const { page } = windowHandle
      await createNewProject(page, { name: PROJECT }, BOX_MS)
      const { channels } = await client.channels.list()
      const project = channels.find((each) => each.name === PROJECT)
      assert.ok(project)
      const places = await openWhereItRuns(page, project.channelId)
      const soon = AbortSignal.any([abort, AbortSignal.timeout(BOX_MS)])
      const reads = (words: RegExp) =>
        waitFor(places.said, (said) => words.test(said), soon, `to read ${words}`)

      cloud.refuse("funds")
      await places.pick()
      await reads(/no money or room left/)
      assert.deepEqual(cloud.machines(), [])

      cloud.refuse("image")
      await places.again()
      await reads(/no longer has the system/)
      assert.deepEqual(cloud.machines(), [])

      cloud.refuse(undefined)
      cloud.trouble("away", true)
      await places.again()
      await reads(/didn’t answer clearly/)
      assert.equal(await places.where(), "here")

      cloud.trouble("away", false)
      cloud.trouble("slow", true)
      cloud.trouble("lose-next-create", true)
      await places.again()
      await waitFor(
        async () => [await places.phase(), await places.where(), await places.said()],
        ([phase, where]) => phase === "settled" && where === "cloud",
        AbortSignal.any([abort, AbortSignal.timeout(2 * BOX_MS)]),
        "the project to run on the box",
      )
      cloud.trouble("slow", false)

      assert.equal(cloud.machines().length, 1)
      assert.equal(cloud.events("create").length, 1)
      assert.match(cloud.events("create")[0], / lost$/)
      assert.deepEqual(cloud.events("remove"), [])
      const { boxes, otherMachines } = await client.cloud.boxes.list()
      assert.deepEqual(
        boxes.map(({ state, machine }) => ({ state, machine })),
        [{ state: "running", machine: cloud.machines()[0] }],
      )
      assert.deepEqual(otherMachines, [])
      assert.deepEqual(windowHandle.errors(), [])
    } finally {
      cloud.close()
    }
  },
)
